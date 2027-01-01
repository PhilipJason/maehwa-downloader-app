import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "./toast";

export const folderPickerButtons = `<div class="folder-picker-actions">
  <button type="button" class="button secondary" data-pick-folder><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v10H3z"/></svg>찾아보기</button>
  <button type="button" class="button secondary" data-reset-folder>기본값</button>
</div>`;

export function mountFolderPicker(host: HTMLElement, inputId: string, useConfiguredDefault=false) {
  const input=host.querySelector<HTMLInputElement>(`#${inputId}`);
  const pick=input?.parentElement?.querySelector<HTMLButtonElement>("[data-pick-folder]");
  const reset=input?.parentElement?.querySelector<HTMLButtonElement>("[data-reset-folder]");
  if(!input || !pick || !reset)return;
  const sync=()=>{reset.disabled=!input.value.trim();};
  input.addEventListener("input",sync);
  reset.onclick=()=>{input.value="";input.dispatchEvent(new Event("input",{bubbles:true}));};
  pick.onclick=async()=>{
    if(pick.disabled)return;
    pick.disabled=true;
    try {
      let initial=input.value.trim();
      if(!initial && useConfiguredDefault) {
        const settings=await invoke<{downloadPath:string|null}>("get_app_settings");
        initial=settings.downloadPath??"";
      }
      if(!initial) {
        const info=await invoke<{downloadDir:string|null}>("get_system_info");
        initial=info.downloadDir??"";
      }
      const selected=await open({directory:true,multiple:false,...(initial?{defaultPath:initial}:{})});
      if(typeof selected==="string" && input.isConnected) {
        input.value=selected;
        input.dispatchEvent(new Event("input",{bubbles:true}));
      }
    } catch(error) { toast(`폴더 선택 실패: ${String(error)}`,"error"); }
    finally {pick.disabled=false;sync();}
  };
  sync();
}
