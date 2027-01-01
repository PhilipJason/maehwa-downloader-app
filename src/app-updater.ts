import { toast } from "./toast";
import { confirmDialog } from "./confirm-dialog";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { invoke } from "@tauri-apps/api/core";

export function mountAppUpdate(host: HTMLElement) {
  const checkButton=host.querySelector<HTMLButtonElement>("#app-update-check")!;
  const installButton=host.querySelector<HTMLButtonElement>("#app-update-install")!;
  const message=host.querySelector<HTMLElement>("#app-update-status")!;
  const notes=host.querySelector<HTMLElement>("#app-update-notes")!;
  let available:Update|null=null;
  let active=true;
  let installing=false;
  const show=(text:string,error=false)=>{if(active){message.textContent=text;message.classList.toggle("error",error);if(error || (!text.includes("중…") && !text.includes("%") && !text.includes(" KB")))toast(text,error?"error":"info")}};
  const discard=async()=>{const old=available;available=null;if(old)await old.close().catch(()=>undefined)};
  checkButton.onclick=async()=>{
    if(checkButton.disabled)return;
    checkButton.disabled=true;installButton.hidden=true;notes.textContent="";
    await discard();show("업데이트 확인 중…");
    try {
      const settings=await invoke<{proxyEnabled:boolean;proxyUrl:string|null}>("get_app_settings");
      const update=await check({timeout:20000, ...(settings.proxyEnabled&&settings.proxyUrl?{proxy:settings.proxyUrl}:{})});
      if(!active){if(update)await update.close();return}
      available=update;
      if(update){show(`새 버전 ${update.version}을 사용할 수 있습니다.`);notes.textContent=update.body??"";installButton.hidden=false}
      else show("최신 버전입니다.");
    } catch {show("업데이트를 확인하지 못했습니다. 네트워크와 릴리스 설정을 확인하세요.",true)}
    finally{checkButton.disabled=false}
  };
  installButton.onclick=async()=>{
    if(!available||installing)return;
    try {
      const queue=await invoke<{status:string}[]>("get_download_queue");
      if(queue.some(t=>["queued","preparing","downloading"].includes(t.status))){show("다운로드 작업이 끝난 후 업데이트하세요.",true);return}
    } catch {show("다운로드 상태를 확인할 수 없습니다.",true);return}
    if(!await confirmDialog({
      title:"업데이트 설치",
      message:"앱이 종료되고 새 버전 설치가 시작됩니다.",
      confirmLabel:"설치"
    }))return;
    installing=true;checkButton.disabled=true;installButton.disabled=true;
    let total:number|undefined;let received=0;
    try {
      await available.downloadAndInstall(event=>{
        if(event.event==="Started"){total=event.data.contentLength;show("업데이트 다운로드 중…")}
        if(event.event==="Progress"){received+=event.data.chunkLength;show(total?`업데이트 다운로드 ${Math.min(100,Math.floor(received/total*100))}%`:`업데이트 다운로드 ${Math.floor(received/1024)} KB`)}
        if(event.event==="Finished")show("서명 확인 및 설치 중…");
      });
      available=null;
    } catch {show("업데이트 설치에 실패했습니다. 다시 확인해 주세요.",true);await discard();installButton.hidden=true}
    finally{installing=false;checkButton.disabled=false;installButton.disabled=false}
  };
  return ()=>{active=false;if(!installing)void discard()};
}
export async function checkForUpdateNotice(): Promise<string|null> {
  try {
    const settings=await invoke<{proxyEnabled:boolean;proxyUrl:string|null}>("get_app_settings");
    const update=await check({timeout:15000,...(settings.proxyEnabled&&settings.proxyUrl?{proxy:settings.proxyUrl}:{})});
    if(!update)return null;
    const version=update.version;
    await update.close();
    return version;
  } catch { return null; }
}
