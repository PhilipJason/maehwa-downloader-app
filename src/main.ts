import { mountSearchFilters, readSearchFilters } from "./search-filters";
import { toast } from "./toast";
import { applyAccent, restoreAccent } from "./accent";
import { enhanceDropdowns } from "./dropdowns";
import { mountTitlebar } from "./window-titlebar";
import { mountTooltips } from "./tooltips";
import { mountFolderPicker } from "./folder-picker";
import { sidebarIcon, sidebarToggleIcon } from "./sidebar-icons";
import { finishStartupSplash } from "./startup-splash";
import { checkForUpdateNotice } from "./app-updater";
import { renderPage, type PageId } from "./pages";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { mountQueue, mountHistory, type DownloadSnapshot } from "./download-ui";
import { mountSettings, type AppSettings } from "./settings-ui";
import { setLanguage, observeLanguage } from "./i18n";

type Video = { id: string; title: string; channelTitle: string; publishedAt: string; description: string; thumbnailUrl: string | null; duration: string; viewCount: number };
type SearchRecord = { id: number; query: string; searchedAt: string };

const items: { id: PageId; label: string; icon: string; group: string }[] = [
  { id: "dashboard", label: "대시보드", icon: "◫", group: "WORKSPACE" },
  { id: "search", label: "검색", icon: "⌕", group: "WORKSPACE" },
  { id: "downloads", label: "다운로드", icon: "↓", group: "LIBRARY" },
  { id: "history", label: "기록", icon: "◷", group: "LIBRARY" },
  { id: "library", label: "미디어 라이브러리", icon: "▤", group: "LIBRARY" },
  { id: "settings", label: "설정", icon: "⚙", group: "PREFERENCES" },
];
const root = document.querySelector<HTMLElement>("#app")!;
restoreAccent();
let current: PageId = "dashboard";
let theme = localStorage.getItem("maehwa-theme") ?? "dark";
const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");
function applyPreferences(settings: AppSettings) {
  applyAccent(settings.accentColor);
  theme=settings.theme==="system"?(systemTheme.matches?"dark":"light"):settings.theme;
  document.documentElement.dataset.theme=theme;
  localStorage.setItem("maehwa-theme",theme);
  setLanguage(settings.language);
}
let systemThemeSelected=false;
systemTheme.addEventListener("change",()=>{if(systemThemeSelected){theme=systemTheme.matches?"dark":"light";document.documentElement.dataset.theme=theme;}});
function applySettings(settings: AppSettings) { systemThemeSelected=settings.theme==="system"; applyPreferences(settings); }
let latestQuery = "";
let searchBusy = false;
let downloadCleanup: (()=>void) | undefined;
let queueRefresh: (()=>Promise<void>) | undefined;
let queueCount: number | undefined;
let pendingDownloadUrl = "";
let sidebarCompact = (()=>{try{return localStorage.getItem("maehwa-sidebar-compact")!=="false"}catch{return true}})();
const expandedSidebarWidth = 246;
function updateSidebarLayout() {
  const shell=root.querySelector<HTMLElement>(".app-shell");
  if(!shell)return;
  shell.classList.toggle("sidebar-compact",sidebarCompact);
  shell.style.setProperty("--sidebar-current-width",`${sidebarCompact?92:expandedSidebarWidth}px`);
  shell.style.setProperty("--sidebar-progress",sidebarCompact?"0":"1");
  const toggle=shell.querySelector<HTMLButtonElement>(".sidebar-toggle");
  if(toggle){
    const label=sidebarCompact?"사이드바 펼치기":"사이드바 접기";
    toggle.title=label;toggle.setAttribute("aria-label",label);toggle.setAttribute("aria-expanded",String(!sidebarCompact));
  }
  const handle=shell.querySelector<HTMLElement>(".sidebar-resizer");
  handle?.setAttribute("aria-valuenow",String(sidebarCompact?92:expandedSidebarWidth));
  handle?.setAttribute("aria-valuetext",sidebarCompact?"축소형":"확대형");
}
function saveSidebarLayout(){
  try{
    localStorage.setItem("maehwa-sidebar-compact",String(sidebarCompact));
  }catch{/* Keep resizing available for this session. */}
}

function render() {
  downloadCleanup?.(); downloadCleanup = undefined; queueRefresh = undefined;
  document.documentElement.dataset.theme = theme;
  const active = items.find((item) => item.id === current)!;
  root.innerHTML = `<div class="app-shell ${sidebarCompact ? "sidebar-compact" : ""}">
    <aside class="sidebar" aria-label="앱 탐색">
      <nav class="nav-groups">${[
        {label:"WORKSPACE",pages:["dashboard"] as PageId[]},
        {label:"LIBRARY",pages:["search","downloads","history","library"] as PageId[]}
      ].map(group=>`<section class="nav-group"><span class="nav-label">${group.label}</span>${group.pages.map(id=>{
        const item=items.find(entry=>entry.id===id)!;
        return `<button type="button" class="nav-item ${current===id?"active":""}" data-page="${id}" title="${item.label}" aria-label="${item.label}" ${current===id?'aria-current="page"':""}><span class="nav-icon">${sidebarIcon(id)}</span><span class="nav-text">${item.label}</span>${id==="downloads"?'<span class="nav-count">'+(queueCount??"—")+'</span>':""}</button>`;
      }).join("")}</section>`).join("")}</nav>
      <div class="sidebar-bottom"><button type="button" class="sidebar-toggle" aria-label="${sidebarCompact?"사이드바 펼치기":"사이드바 접기"}" title="${sidebarCompact?"사이드바 펼치기":"사이드바 접기"}" aria-expanded="${!sidebarCompact}">${sidebarToggleIcon()}<span>사이드바 접기</span></button></div>
    </aside>
    <div class="sidebar-resizer" role="separator" tabindex="0" aria-label="사이드바 축소 및 확대" aria-orientation="vertical" aria-valuemin="92" aria-valuemax="246"></div>
    <main class="main-area ${current === "dashboard" ? "dashboard-view" : ""}">
      <div class="page-wrap"><div class="page-heading"><div><div class="eyebrow">${active.group}</div><h1>${active.label}</h1><p>${pageDescription(current)}</p></div>${current === "downloads" ? '<button class="button secondary" data-action="add">＋ URL 추가</button>' : ""}</div><div id="page-content">${renderPage(current)}</div></div>
    </main>
  </div>`;
  bind();
  enhanceDropdowns(root);
}
function pageDescription(page: PageId) {
  return ({ dashboard: "미디어 작업과 라이브러리 현황을 한눈에 확인하세요.", search: "YouTube에서 영상을 찾고 다운로드할 항목을 살펴보세요.", downloads: "진행 중이거나 대기 중인 작업을 관리합니다.", history: "완료 및 실패한 작업 기록을 확인합니다.", library: "다운로드한 미디어 파일을 모아 관리합니다.", settings: "앱 환경과 로컬 도구 설정을 관리합니다." })[page];
}
function bind() {
  updateSidebarLayout();
  root.querySelector(".sidebar-toggle")?.addEventListener("click",()=>{
    sidebarCompact=!sidebarCompact;
    updateSidebarLayout();saveSidebarLayout();
  });
  const handle=root.querySelector<HTMLElement>(".sidebar-resizer");
  if(handle){
    let pointer:number|null=null;
    let anchorX=0;
    const shell=root.querySelector<HTMLElement>(".app-shell")!;
    handle.addEventListener("pointerdown",event=>{
      if(event.button!==0)return;
      event.preventDefault();pointer=event.pointerId;
      anchorX=event.clientX;
      handle.setPointerCapture(pointer);
      shell.classList.add("is-resizing-sidebar");
    });
    handle.addEventListener("pointermove",event=>{
      if(pointer!==event.pointerId)return;
      const delta=event.clientX-anchorX;
      if((sidebarCompact && delta>=24)||(!sidebarCompact && delta<=-24)){
        sidebarCompact=!sidebarCompact;
        anchorX=event.clientX;
        updateSidebarLayout();
      }
    });
    const finish=()=>{
      if(pointer===null)return;
      pointer=null;
      shell.classList.remove("is-resizing-sidebar");
      updateSidebarLayout();saveSidebarLayout();
    };
    handle.addEventListener("pointerup",finish);
    handle.addEventListener("pointercancel",finish);
    handle.addEventListener("lostpointercapture",finish);
    handle.addEventListener("keydown",event=>{
      if(!["ArrowLeft","ArrowRight","Home","End","Enter"," "].includes(event.key))return;
      event.preventDefault();
      if(event.key==="Enter"||event.key===" ")sidebarCompact=!sidebarCompact;
      else if(event.key==="Home")sidebarCompact=true;
      else if(event.key==="End"||event.key==="ArrowRight")sidebarCompact=false;
      else if(event.key==="ArrowLeft")sidebarCompact=true;
      updateSidebarLayout();saveSidebarLayout();
    });
  }
  root.querySelectorAll<HTMLElement>("[data-page]").forEach((el) => el.addEventListener("click", () => { current = el.dataset.page as PageId; render(); }));
  root.querySelectorAll<HTMLElement>("[data-action]").forEach((el) => el.addEventListener("click", () => { if (el.dataset.action === "app-update") { current="settings";render();root.querySelector<HTMLButtonElement>('[data-pref-tab="about"]')?.click(); } if (el.dataset.action === "add") { current = "downloads"; render(); root.querySelector<HTMLInputElement>("#download-url")?.focus(); } }));
  const unifiedInput=root.querySelector<HTMLInputElement>("#search-input");
  unifiedInput?.addEventListener("input",()=>updateSearchInputMode(unifiedInput.value));
  if(unifiedInput) updateSearchInputMode(unifiedInput.value);
  root.querySelector<HTMLFormElement>("#search-form")?.addEventListener("submit", (event) => { event.preventDefault(); const input = root.querySelector<HTMLInputElement>("#search-input")!; const value=input.value.trim(); if(isDirectVideoUrl(value)){void lookupUrl(value.toLowerCase().startsWith("www.")?`https://${value}`:value)}else{void runSearch(value, root.querySelector<HTMLSelectElement>("#sort-order")!.value)} });
  root.querySelector<HTMLSelectElement>("#sort-order")?.addEventListener("change", (event) => { if (latestQuery) void runSearch(latestQuery, (event.currentTarget as HTMLSelectElement).value); });
  root.querySelectorAll<HTMLButtonElement>("[data-tab]").forEach((button) => button.addEventListener("click", () => { root.querySelectorAll("[data-tab]").forEach((tab) => tab.classList.remove("selected")); button.classList.add("selected"); }));
  root.querySelector<HTMLFormElement>("#download-form")?.addEventListener("submit",(event)=>{event.preventDefault();void addDownloadFromForm()});
  root.querySelector<HTMLSelectElement>("#download-media")?.addEventListener("change",()=>updateDownloadFormats());
  root.querySelector<HTMLSelectElement>("#download-concurrency")?.addEventListener("change",event=>void saveDownloadConcurrency(Number((event.currentTarget as HTMLSelectElement).value)));
  if(current==="downloads"){
    mountFolderPicker(root,"download-path",true);
    const input=root.querySelector<HTMLInputElement>("#download-url");if(input)input.value=pendingDownloadUrl;
    pendingDownloadUrl="";updateDownloadFormats();void loadDownloadConcurrency();
    const queue=mountQueue(root.querySelector<HTMLElement>("#download-queue")!,root.querySelector<HTMLElement>("#queue-feedback")!,setQueueCount);
    queueRefresh=queue.refresh;downloadCleanup=queue.destroy;
    root.querySelector("#refresh-queue")?.addEventListener("click",()=>void queue.refresh());
  }
  if(current==="history")downloadCleanup=mountHistory(root);
  root.querySelector("#video-detail")?.addEventListener("click",event=>{const button=(event.target as HTMLElement).closest<HTMLButtonElement>("#download-from-video");if(button){const url=root.querySelector<HTMLElement>("#detail-video-url")?.textContent;if(url){pendingDownloadUrl=url;current="downloads";render()}}});
  if (current === "settings") downloadCleanup=mountSettings(root.querySelector<HTMLElement>("#page-content")!,applySettings,()=>{current="history";render()});
  if (current === "search") { mountSearchFilters(root); void loadSearchHistory(); }
}
function setSearchNotice(text: string, isError = false) { const notice=root.querySelector<HTMLElement>("#search-notice");if(text)toast(text,isError?"error":"info"); if(notice)notice.textContent=""; }
function isDirectVideoUrl(value:string){return /^https?:\/\//i.test(value.trim())||/^www\./i.test(value.trim())}
function updateSearchInputMode(value:string){const url=isDirectVideoUrl(value);const sort=root.querySelector<HTMLSelectElement>("#sort-order"),submit=root.querySelector<HTMLButtonElement>("#search-submit");if(sort)sort.hidden=url;const filters=root.querySelector<HTMLElement>("#search-filters");if(filters)filters.hidden=url;if(submit&&!submit.disabled)submit.textContent=url?"정보 조회":"검색"}
async function runSearch(query: string, order: string) {
  query=query.trim(); if(!query){setSearchNotice("검색어를 입력해 주세요.",true);return} if(searchBusy)return;
  searchBusy=true;latestQuery=query;const submit=root.querySelector<HTMLButtonElement>("#search-submit");if(submit){submit.disabled=true;submit.textContent="검색 중…"}setSearchNotice("");renderVideoResults(null,"YouTube 검색 중…");
  try { const videos=await invoke<Video[]>("youtube_search",{query,order,filters:readSearchFilters(root)}); renderVideoResults(videos,`${videos.length}개의 동영상`);setSearchNotice("");await loadSearchHistory(); }
  catch(error){renderVideoResults([],"검색을 완료하지 못했습니다.");setSearchNotice(String(error),true);}
  finally{searchBusy=false;if(submit){submit.disabled=false;submit.textContent="검색"}}
}
function renderVideoResults(videos: Video[] | null, caption: string) {
  const list=root.querySelector<HTMLElement>("#search-results"),cap=root.querySelector<HTMLElement>("#results-caption");if(!list)return;if(cap)cap.textContent=caption;list.replaceChildren();
  if(videos===null){list.innerHTML='<div class="loading-state"><span class="spinner"></span> YouTube 검색 중…</div>';return}
  if(videos.length===0){list.innerHTML='<div class="empty-state"><div class="empty-icon">⌕</div><h3>검색 결과가 없습니다</h3><p>검색어를 바꾸거나 철자를 확인해 주세요.</p></div>';return}
  const container=document.createElement("div");container.className="video-list";
  for(const video of videos) {
    const row=document.createElement("button");row.className="video-row";row.type="button";
    const preview=document.createElement("span");preview.className="video-preview";
    if(video.thumbnailUrl){const thumb=document.createElement("img");thumb.className="video-thumb";thumb.alt="";thumb.loading="lazy";thumb.src=video.thumbnailUrl;preview.append(thumb);}
    if(video.duration){const duration=document.createElement("span");duration.className="video-duration";duration.textContent=formatDuration(video.duration);preview.append(duration);}
    const copy=document.createElement("span");copy.className="video-copy";
    const title=document.createElement("b");title.textContent=video.title;
    const channel=document.createElement("span");channel.className="video-channel";channel.textContent=video.channelTitle;
    const meta=document.createElement("small");meta.className="video-meta";
    for(const value of [formatDate(video.publishedAt),`조회수 ${video.viewCount.toLocaleString()}`]){const item=document.createElement("span");item.textContent=value;meta.append(item);}
    copy.append(title,channel,meta);row.append(preview,copy);row.addEventListener("click",()=>void showVideoDetail(video.id));container.append(row);
  }
  list.append(container);
}
function formatDate(value:string){const date=new Date(value);return Number.isNaN(date.getTime())?value:date.toLocaleDateString("ko-KR")}
function formatDuration(value:string){if(!value)return "길이 정보 없음";const m=value.match(/^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$/);return m?`${Number(m[1]??0)>0?`${Number(m[1])}:`:""}${String(Number(m[2]??0)).padStart(2,"0")}:${String(Number(m[3]??0)).padStart(2,"0")}`:value}
async function showVideoDetail(id:string, prefetched?:Video){const host=root.querySelector<HTMLElement>("#video-detail"),searchPanel=root.querySelector<HTMLElement>(".search-panel"),resultsPanel=root.querySelector<HTMLElement>("#results-panel");if(!host)return;searchPanel?.setAttribute("hidden","");resultsPanel?.setAttribute("hidden","");host.hidden=false;host.replaceChildren();const loading=document.createElement("section");loading.className="panel detail-page";loading.innerHTML='<div class="detail-toolbar"><button class="button secondary" data-back-search>← 검색으로 돌아가기</button></div><div class="loading-state"><span class="spinner"></span> 동영상 정보 조회 중…</div>';host.append(loading);host.querySelector("[data-back-search]")?.addEventListener("click",closeVideoDetail);window.scrollTo({top:0,behavior:"smooth"});try{const video=prefetched??await invoke<Video>("youtube_get_video",{videoId:id});if(!host.isConnected)return;host.replaceChildren();const panel=document.createElement("section");panel.className="panel detail-page";const toolbar=document.createElement("div");toolbar.className="detail-toolbar";const back=document.createElement("button");back.className="button secondary";back.textContent="← 검색 결과로 돌아가기";back.addEventListener("click",closeVideoDetail);const add=document.createElement("button");add.className="button primary";add.id="download-from-video";add.textContent="다운로드 옵션 선택";toolbar.append(back,add);const content=document.createElement("div");content.className="detail-content";if(video.thumbnailUrl){const img=document.createElement("img");img.className="detail-thumbnail";img.src=video.thumbnailUrl;img.alt=`${video.title} 썸네일`;content.append(img)}const info=document.createElement("div");info.className="detail-info";const title=document.createElement("h1");title.textContent=video.title;const meta=document.createElement("p");meta.className="detail-meta";meta.textContent=`${video.channelTitle} · ${formatDate(video.publishedAt)} · ${formatDuration(video.duration)} · 조회수 ${video.viewCount.toLocaleString()}`;const descriptionTitle=document.createElement("h2");descriptionTitle.textContent="동영상 설명";const description=document.createElement("p");description.className="detail-description";description.textContent=video.description||"설명이 없습니다.";const fields=document.createElement("dl");fields.className="detail-fields";for(const [label,value] of [["채널명",video.channelTitle],["업로드 날짜",formatDate(video.publishedAt)],["동영상 길이",formatDuration(video.duration)],["조회수",video.viewCount.toLocaleString()],["동영상 ID",video.id],["원본 URL",`https://www.youtube.com/watch?v=${video.id}`]]){const row=document.createElement("div");const term=document.createElement("dt");term.textContent=label;const detail=document.createElement("dd");detail.textContent=value;if(label==="원본 URL")detail.id="detail-video-url";row.append(term,detail);fields.append(row)}info.append(title,meta,fields,descriptionTitle,description);content.append(info);panel.append(toolbar,content);host.append(panel)}catch(error){host.replaceChildren();const panel=document.createElement("section");panel.className="panel detail-page";const toolbar=document.createElement("div");toolbar.className="detail-toolbar";const back=document.createElement("button");back.className="button secondary";back.textContent="← 검색 결과로 돌아가기";back.addEventListener("click",closeVideoDetail);toolbar.append(back);const notice=document.createElement("p");notice.className="detail-error";notice.textContent="동영상 정보를 불러오지 못했습니다.";toast(`동영상 정보를 불러오지 못했습니다: ${String(error)}`,"error");panel.append(toolbar,notice);host.append(panel)}}
function closeVideoDetail(){const host=root.querySelector<HTMLElement>("#video-detail"),searchPanel=root.querySelector<HTMLElement>(".search-panel"),resultsPanel=root.querySelector<HTMLElement>("#results-panel");if(host){host.hidden=true;host.replaceChildren()}searchPanel?.removeAttribute("hidden");resultsPanel?.removeAttribute("hidden");window.scrollTo({top:0,behavior:"smooth"})}
async function lookupUrl(url:string){const button=root.querySelector<HTMLButtonElement>("#search-submit");if(button){button.disabled=true;button.textContent="조회 중…"}setSearchNotice("");try{const video=await invoke<Video>("youtube_get_by_url",{url});await showVideoDetail(video.id,video)}catch(error){setSearchNotice(String(error),true)}finally{if(button){button.disabled=false;updateSearchInputMode(root.querySelector<HTMLInputElement>("#search-input")?.value??"")}}}
async function loadSearchHistory(){const host=root.querySelector<HTMLElement>("#search-history");if(!host)return;try{const rows=await invoke<SearchRecord[]>("get_search_history");host.replaceChildren();if(!rows.length)return;const label=document.createElement("span");label.className="history-label";label.textContent="최근 검색";host.append(label);for(const row of rows){const item=document.createElement("span");item.className="history-chip";const search=document.createElement("button");search.textContent=row.query;search.addEventListener("click",()=>{const input=root.querySelector<HTMLInputElement>("#search-input");if(input)input.value=row.query;void runSearch(row.query,root.querySelector<HTMLSelectElement>("#sort-order")?.value??"relevance")});const remove=document.createElement("button");remove.textContent="×";remove.setAttribute("aria-label",`${row.query} 기록 삭제`);remove.addEventListener("click",async()=>{try{await invoke("delete_search_history",{id:row.id});await loadSearchHistory()}catch(error){toast(String(error),"error")}});item.append(search,remove);host.append(item)}const clear=document.createElement("button");clear.className="clear-history";clear.textContent="전체 삭제";clear.addEventListener("click",async()=>{try{await invoke("clear_search_history");await loadSearchHistory()}catch(error){toast(String(error),"error")}});host.append(clear)}catch(error){toast(`검색 기록을 불러오지 못했습니다: ${String(error)}`,"error")}}
function updateDownloadFormats(){const type=root.querySelector<HTMLSelectElement>("#download-media")?.value,format=root.querySelector<HTMLSelectElement>("#download-format"),resolution=root.querySelector<HTMLElement>("#resolution-field"),quality=root.querySelector<HTMLElement>("#audio-quality-field");if(!format)return;format.replaceChildren(...(type==="audio"?[new Option("MP3","mp3"),new Option("M4A","m4a")]:[new Option("MP4","mp4"),new Option("WebM","webm")]));if(resolution)resolution.hidden=type==="audio";if(quality)quality.hidden=type!=="audio";enhanceDropdowns(root)}
async function loadDownloadConcurrency(){const select=root.querySelector<HTMLSelectElement>("#download-concurrency");if(!select)return;try{const settings=await invoke<AppSettings>("get_app_settings");select.value=String(settings.concurrentDownloads);const format=root.querySelector<HTMLSelectElement>("#download-format"),resolution=root.querySelector<HTMLSelectElement>("#download-resolution");if(format)format.value=settings.defaultVideoFormat;if(resolution)resolution.value=settings.defaultResolution;enhanceDropdowns(root)}catch(error){const notice=root.querySelector<HTMLElement>("#download-notice");if(notice){toast(String(error),"error")}}}
async function saveDownloadConcurrency(value:number){const notice=root.querySelector<HTMLElement>("#download-notice");try{const settings=await invoke<AppSettings>("get_app_settings");await invoke("save_app_settings",{settings:{...settings,concurrentDownloads:value}});if(notice){toast(`동시에 실행할 다운로드 수를 ${value}개로 저장했습니다.`,"success")}}catch(error){if(notice){toast(String(error),"error")}}}
async function addDownloadFromForm(){const input=root.querySelector<HTMLInputElement>("#download-url"),notice=root.querySelector<HTMLElement>("#download-notice"),button=root.querySelector<HTMLButtonElement>("#download-submit");if(!input||!notice)return;const request={url:input.value.trim(),mediaType:root.querySelector<HTMLSelectElement>("#download-media")?.value??"video",format:root.querySelector<HTMLSelectElement>("#download-format")?.value??"mp4",resolution:root.querySelector<HTMLSelectElement>("#download-resolution")?.value??"best",audioQuality:root.querySelector<HTMLSelectElement>("#download-audio-quality")?.value??"0",outputDir:root.querySelector<HTMLInputElement>("#download-path")?.value.trim()||null,fileName:root.querySelector<HTMLInputElement>("#download-name")?.value.trim()||null};if(!request.url){toast("YouTube 동영상 URL을 입력하세요.","error");return}if(button){button.disabled=true;button.textContent="추가 중…"}try{await invoke<DownloadSnapshot>("add_download",{request});toast("작업을 대기열에 추가했습니다.","success");input.value="";await queueRefresh?.()}catch(error){toast(String(error),"error")}finally{if(button){button.disabled=false;button.textContent="대기열에 추가"}}}
async function persistTheme(nextTheme: string) {
  try {
    const settings=await invoke<AppSettings>("get_app_settings");
    const next={...settings,theme:nextTheme};
    await invoke("save_app_settings",{settings:next}); applySettings(next);
    const selector=root.querySelector<HTMLSelectElement>("#pref-theme"); if(selector)selector.value=next.theme;enhanceDropdowns(root);
  } catch(error) { toast("테마를 저장하지 못했습니다. "+String(error),"error"); }
}
function setQueueCount(count:number) {
  queueCount=count;
  const badge=root.querySelector<HTMLElement>(".nav-count");if(badge)badge.textContent=String(count);
}
async function refreshQueueCount() {
  try {
    const tasks=await invoke<DownloadSnapshot[]>("get_download_queue");
    setQueueCount(tasks.filter(t=>["queued","preparing","downloading"].includes(t.status)).length);
  } catch { /* The queue page reports connection errors. */ }
}
mountTooltips();
mountTitlebar(page=>{
  current=page;
  render();
  if(page==="search") root.querySelector<HTMLInputElement>("#search-input")?.focus();
},()=>persistTheme(theme==="dark"?"light":"dark"));
observeLanguage();
render();
void refreshQueueCount();
const observedDownloads = new Map<string,string>();
let observingDownloads = false;
let observeAgain = false;
let observeTimer: number | undefined;
async function observeDownloads() {
  if (observingDownloads) { observeAgain = true; return; }
  observingDownloads = true;
  try {
    const tasks = await invoke<DownloadSnapshot[]>("get_download_queue");
    for (const task of tasks) {
      const previous = observedDownloads.get(task.id);
      if (previous && previous !== task.status) {
        if (task.status === "completed") toast(`${task.title} 다운로드가 완료되었습니다.`,"success");
        if (task.status === "failed") toast(`${task.title}: ${task.error ?? "다운로드에 실패했습니다."}`,"error");
        if (task.status === "cancelled") toast("다운로드가 취소되었습니다.");
      }
      observedDownloads.set(task.id,task.status);
    }
    const ids = new Set(tasks.map(task=>task.id));
    for (const id of observedDownloads.keys()) if (!ids.has(id)) observedDownloads.delete(id);
    setQueueCount(tasks.filter(t=>["queued","preparing","downloading"].includes(t.status)).length);
  } catch { /* Queue actions report their own errors. */ }
  finally {
    observingDownloads = false;
    if (observeAgain) { observeAgain = false; void observeDownloads(); }
  }
}
void observeDownloads();
void listen("download-queue-changed",()=>{
  if (observeTimer !== undefined) return;
  observeTimer=window.setTimeout(()=>{observeTimer=undefined;void observeDownloads()},200);
}).catch(()=>undefined);
async function initializePreferences() {
  let timer:ReturnType<typeof setTimeout>|undefined;
  try {
    const settings=await Promise.race([
      invoke<AppSettings>("get_app_settings"),
      new Promise<null>(resolve=>{timer=setTimeout(()=>resolve(null),6000)})
    ]);
    if(!settings)return;
    applySettings(settings);
    const allowed:PageId[]=["dashboard","search","downloads","settings"];
    if(allowed.includes(settings.startupPage as PageId) && current==="dashboard" && settings.startupPage!=="dashboard") {
      current=settings.startupPage as PageId;render();
    }
  } catch { /* Start with the default preferences if IPC is unavailable. */ }
  finally { if(timer)clearTimeout(timer); }
}
void initializePreferences().finally(()=>finishStartupSplash());

if(import.meta.env.PROD) {
  void checkForUpdateNotice().then(version=>{
    if(!version)return;
    toast(`새 버전 ${version}이 있습니다. 설정의 정보에서 업데이트를 확인하세요.`,"info");
  });
}
