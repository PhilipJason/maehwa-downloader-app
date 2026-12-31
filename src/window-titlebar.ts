import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "./toast";
import logo from "./assets/maehwa-logo.png";

const paths = {
  theme: '<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5v17"/><path fill="currentColor" stroke="none" d="M12 3.5a8.5 8.5 0 0 0 0 17z"/>',
  search: '<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4.5 4.5"/>',
  settings: '<path d="M9.6 2.8h4.8l.6 2.2a7.6 7.6 0 0 1 1.7 1l2.1-.8 2.4 4.1-1.7 1.5c.1.6.1 1.3 0 1.9l1.7 1.5-2.4 4.1-2.1-.8a7.6 7.6 0 0 1-1.7 1l-.6 2.2H9.6L9 18.5a7.6 7.6 0 0 1-1.7-1l-2.1.8-2.4-4.1 1.7-1.5a7.6 7.6 0 0 1 0-1.9L2.8 9.3l2.4-4.1 2.1.8a7.6 7.6 0 0 1 1.7-1l.6-2.2H9.6z"/><circle cx="12" cy="12" r="3"/>',
  minimize: '<path d="M5 12h14"/>',
  maximize: '<rect x="5" y="5" width="14" height="14" rx="1"/>',
  restore: '<path d="M8 8V5h11v11h-3"/><rect x="5" y="8" width="11" height="11" rx="1"/>',
  close: '<path d="m6 6 12 12M18 6 6 18"/>',
};
function icon(path: string, strokeWidth = "1.6") {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${strokeWidth}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`;
}

export function mountTitlebar(navigate: (page: "search" | "settings") => void, toggleTheme:()=>Promise<void>) {
  const bar = document.createElement("header");
  bar.className = "window-titlebar";
  bar.innerHTML = `
    <div class="window-brand"><img src="${logo}" alt=""><span><strong>Maehwa</strong> Downloader</span></div>
    <div class="titlebar-drag-space" aria-hidden="true"></div>
    <div class="titlebar-shortcuts">
      <button type="button" data-title-action="search" aria-label="검색" title="검색">${icon(paths.search)}</button>
      <button type="button" data-title-action="settings" aria-label="설정" title="설정">${icon(paths.settings, "1.7")}</button>
      <button type="button" data-title-action="theme" aria-label="테마 전환" title="테마 전환">${icon(paths.theme)}</button>
    </div>
    <div class="window-controls" hidden>
      <button type="button" data-window="minimize" aria-label="최소화" title="최소화">${icon(paths.minimize)}</button>
      <button type="button" data-window="maximize" aria-label="최대화" title="최대화">${icon(paths.maximize)}</button>
      <button type="button" data-window="close" aria-label="창 닫기" title="창 닫기">${icon(paths.close)}</button>
    </div>`;
  document.body.prepend(bar);
  bar.querySelector('[data-title-action="search"]')?.addEventListener("click",()=>navigate("search"));
  bar.querySelector('[data-title-action="settings"]')?.addEventListener("click",()=>navigate("settings"));
  const themeButton=bar.querySelector<HTMLButtonElement>('[data-title-action="theme"]')!;
  themeButton.addEventListener("click",()=>{themeButton.disabled=true;void toggleTheme().finally(()=>{themeButton.disabled=false})});
  if (!isTauri()) return;
  const win = getCurrentWindow();
  const controls = bar.querySelector<HTMLElement>(".window-controls")!;
  controls.hidden = false;
  const maximize = bar.querySelector<HTMLButtonElement>('[data-window="maximize"]')!;
  const run = (action: ()=>Promise<unknown>) => { void action().catch(()=>toast("창을 제어하지 못했습니다.","error")); };
  const sync = () => run(async()=>{
    const maximized = await win.isMaximized();
    maximize.innerHTML = icon(maximized ? paths.restore : paths.maximize);
    maximize.setAttribute("aria-label",maximized ? "이전 크기로 복원" : "최대화");
    maximize.title = maximized ? "이전 크기로 복원" : "최대화";
    bar.classList.toggle("is-maximized",maximized);
  });
  bar.querySelector('[data-window="minimize"]')?.addEventListener("click",()=>run(()=>win.minimize()));
  maximize.addEventListener("click",()=>run(()=>win.toggleMaximize()));
  bar.querySelector('[data-window="close"]')?.addEventListener("click",()=>run(()=>win.close()));
  bar.addEventListener("mousedown",event=>{
    if (event.button !== 0 || (event.target as Element).closest("button")) return;
    if (event.detail === 2) { run(()=>win.toggleMaximize()); return; }
    run(()=>win.startDragging());
  });
  sync();
  void win.onResized(sync).catch(()=>undefined);
}
