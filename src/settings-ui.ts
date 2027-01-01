import { toast } from "./toast";
import { folderPickerButtons, mountFolderPicker } from "./folder-picker";
import { confirmDialog } from "./confirm-dialog";
import { ACCENTS, applyAccent, defaultAccent } from "./accent";
import { enhanceDropdowns } from "./dropdowns";
import { mountAppUpdate } from "./app-updater";
import { invoke } from "@tauri-apps/api/core";

export type AppSettings = {
  downloadPath: string | null; ytdlpPath: string | null; ffmpegPath: string | null;
  defaultVideoFormat: string; defaultResolution: string; concurrentDownloads: number;
  theme: string; notificationsEnabled: boolean; proxyEnabled: boolean; proxyUrl: string | null;
  language: string; startupPage: string; filenameMode: string; accentColor: string;
};
type ToolStatus = { status: "ready" | "missing" | "error"; executablePath: string | null; version: string | null; error: string | null };
type SystemInfo = { os: string; arch: string; appDataDir: string };
const sections = [["general","일반"],["download","다운로드"],["tools","로컬 도구"],["network","네트워크"],["data","데이터"],["about","정보"]];
const field = (label: string, help: string, control: string) => `<div class="pref-row"><div><b>${label}</b><small>${help}</small></div><div class="pref-control">${control}</div></div>`;
const select = (id: string, options: [string,string][]) => `<select id="${id}">${options.map(([v,t])=>`<option value="${v}">${t}</option>`).join("")}</select>`;
const input = (id: string, placeholder: string) => `<input id="${id}" placeholder="${placeholder}" autocomplete="off" />`;
const section = (id: string, title: string, body: string) => `<section class="panel pref-section" data-pref-section="${id}" ${id==="general"?"":"hidden"}><div class="panel-header"><h2>${title}</h2></div>${body}</section>`;

export function renderSettingsPage() {
  return `<div class="pref-layout"><nav class="pref-nav" aria-label="설정 분류">${sections.map(([id,label],i)=>`<button type="button" class="settings-link ${i===0?"active":""}" data-pref-tab="${id}">${label}</button>`).join("")}</nav>
  <div class="pref-content"><form id="preferences-form">
  ${section("general","일반 설정",
    field("테마","앱의 색상 테마를 선택합니다.",select("pref-theme",[["dark","다크"],["light","라이트"],["system","시스템 설정 따르기"]]))+
    field("강조 색상","선택한 색을 메뉴, 아이콘과 스크롤바에 적용합니다.",
      `<div class="accent-palette" role="group" aria-label="강조 색상 선택">${ACCENTS.map(([name,color])=>
        `<button type="button" class="accent-swatch" data-accent="${color}" style="--swatch:${color}" title="${name}" aria-label="${name} 강조 색상" aria-pressed="false"></button>`).join("")}</div>`)+
    field("언어","인터페이스 표시 언어입니다.",select("pref-language",[["ko","한국어"],["en","English"]]))+
    field("시작 화면","앱 실행 시 표시할 페이지입니다.",select("pref-startup",[["dashboard","대시보드"],["search","검색"],["downloads","다운로드"],["settings","설정"]])))}
  ${section("download","다운로드 설정",
    field("기본 저장 폴더","비워 두면 Windows 다운로드 폴더를 사용합니다.",`<div class="folder-picker">${input("pref-path","기본 다운로드 폴더")}${folderPickerButtons}</div>`)+
    field("동시 다운로드","실행 중인 작업을 포함한 최대 동시 작업 수입니다.",select("pref-concurrency",Array.from({length:8},(_,i)=>[String(i+1),`${i+1}개`])) )+
    field("기본 영상 형식","새 다운로드 폼에 적용됩니다.",select("pref-format",[["mp4","MP4"],["webm","WebM"]]))+
    field("기본 화질","새 다운로드의 최대 해상도입니다.",select("pref-resolution",[["best","최고 화질"],["2160","4K (2160p)"],["1440","1440p"],["1080","1080p"],["720","720p"],["480","480p"]]))+
    field("자동 파일명","직접 파일명을 입력하지 않은 경우 적용됩니다.",select("pref-filename",[["title_id","제목과 동영상 ID"],["title","제목만"],["id","동영상 ID만"]])) )}
  ${section("tools","로컬 도구",
    `<p class="pref-note">경로를 비우면 앱 전용 도구 또는 PATH에서 검색합니다. FFprobe는 FFmpeg와 같은 폴더에서 확인합니다.</p>
    <div class="pref-tool"><b>yt-dlp</b><small id="pref-ytdlp-status">확인 중</small>${input("pref-ytdlp","yt-dlp 실행 파일 경로")}</div>
    <div class="pref-tool"><b>FFmpeg</b><small id="pref-ffmpeg-status">확인 중</small>${input("pref-ffmpeg","FFmpeg 실행 파일 경로")}</div>
    <div class="pref-tool"><b>FFprobe</b><small id="pref-ffprobe-status">확인 중</small></div>
    <div class="pref-actions"><button type="button" class="button secondary" id="pref-check-tools">상태 확인</button><button type="button" class="button secondary" id="pref-install">설치 / 업데이트 / 복구</button></div>`)}
  ${section("network","네트워크 설정",
    field("프록시 사용","저장된 프록시를 검색, 다운로드 및 도구 설치에 적용합니다.",'<input type="checkbox" id="pref-proxy-enabled" />')+
    field("프록시 주소","인증정보 없이 HTTP 또는 HTTPS 주소를 입력하세요.",input("pref-proxy","http://127.0.0.1:8080"))+
    `<div class="pref-actions"><button type="button" class="button secondary" id="pref-network-check">저장된 설정으로 연결 확인</button></div>`)}
  ${section("data","데이터 관리",
    field("데이터 저장 위치","설정, 데이터베이스 및 로그가 저장되는 폴더입니다.",'<span id="pref-data-dir">확인 중</span>')+
    field("다운로드 기록","완료·실패·취소 기록을 삭제합니다. 실제 파일과 실행 중인 작업은 유지됩니다.",'<button type="button" class="button secondary" id="pref-clear">기록 전체 삭제</button>')+
    '<div class="pref-actions"><button type="button" class="button secondary" id="pref-history">기록 보기</button></div>')}
  ${section("about","앱 정보",
    field("앱 버전","현재 실행 중인 앱 버전입니다.",'<span id="pref-version">확인 중</span>')+
    field("시스템 정보","운영체제와 CPU 아키텍처입니다.",'<span id="pref-system">확인 중</span>')+
    `<div class="pref-license"><b>오픈소스 고지</b><pre id="pref-notices">확인 중</pre><div class="pref-actions">
    ${select("pref-license",[["ytdlp","yt-dlp"],["ytdlp_dependencies","yt-dlp · 구성 요소"],["ffmpeg","FFmpeg"]])}
    <button type="button" class="button secondary" id="pref-license-open">라이선스 보기</button></div><pre id="pref-license-text" hidden></pre></div><div class="pref-license"><b>앱 업데이트</b><div class="pref-actions"><button type="button" class="button secondary" id="app-update-check">업데이트 확인</button><button type="button" class="button primary" id="app-update-install" hidden>업데이트 설치</button></div><p id="app-update-status" role="status"></p><pre id="app-update-notes"></pre></div>`)}
  <div class="pref-actions pref-save"><button class="button primary" type="submit" id="pref-save" disabled>설정 저장</button><span id="pref-feedback" role="status" aria-live="polite"></span></div>
  </form></div></div>`;
}

export function mountSettings(host: HTMLElement, onSaved: (s: AppSettings)=>void, openHistory: ()=>void) {
  mountFolderPicker(host,"pref-path");
  let active = true;
  const cleanupUpdater=mountAppUpdate(host);
  const el = <T extends HTMLElement>(id: string) => host.querySelector<T>(`#${id}`)!;
  const value = (id: string) => el<HTMLInputElement | HTMLSelectElement>(id).value.trim();
  const set = (id: string, v: string | null) => {
    const input=el<HTMLInputElement | HTMLSelectElement>(id);
    input.value=v??"";
    if(id==="pref-path")input.dispatchEvent(new Event("input",{bubbles:true}));
  };
  const selectAccent=(color:string)=>host.querySelectorAll<HTMLButtonElement>("[data-accent]").forEach(button=>
    button.setAttribute("aria-pressed",String(button.dataset.accent===color)));
  const feedback = (text: string, error = false) => { if (!active) return; const node=el("pref-feedback"); node.textContent=""; if(text)toast(text,error?"error":text.includes("중…")?"info":"success"); };
  const busy = async (button: HTMLButtonElement, action: ()=>Promise<void>) => {
    if(button.disabled)return; button.disabled=true;
    try { await action(); } catch(error) { feedback(String(error),true); } finally { button.disabled=false; }
  };
  const fill = (s: AppSettings) => {
    selectAccent(s.accentColor??defaultAccent);
    for (const [id,v] of Object.entries({"pref-theme":s.theme,"pref-language":s.language,"pref-startup":s.startupPage,
      "pref-path":s.downloadPath,"pref-concurrency":String(s.concurrentDownloads),"pref-format":s.defaultVideoFormat,
      "pref-resolution":s.defaultResolution,"pref-filename":s.filenameMode,"pref-ytdlp":s.ytdlpPath,
      "pref-ffmpeg":s.ffmpegPath,"pref-proxy":s.proxyUrl})) set(id,v);
    el<HTMLInputElement>("pref-proxy-enabled").checked=s.proxyEnabled;
    enhanceDropdowns(host);
  };
  let accentSaving=false;
  host.querySelectorAll<HTMLButtonElement>("[data-accent]").forEach(button=>button.addEventListener("click",async()=>{
    const color=button.dataset.accent!;
    if(accentSaving||button.getAttribute("aria-pressed")==="true")return;
    accentSaving=true;
    let previous=defaultAccent as string;
    try{
      const settings=await invoke<AppSettings>("get_app_settings");
      previous=settings.accentColor??defaultAccent;
      applyAccent(color);selectAccent(color);
      const next={...settings,accentColor:color};
      await invoke("save_app_settings",{settings:next});onSaved(next);
    }catch(error){applyAccent(previous);selectAccent(previous);toast(String(error),"error")}
    finally{accentSaving=false}
  }));
  const checkTools = async () => {
    await Promise.all((["ytdlp","ffmpeg","ffprobe"] as const).map(async name => {
      const node=el(`pref-${name}-status`); node.textContent="확인 중";
      try { const t=await invoke<ToolStatus>(`check_${name}`); if(active) { const badge=document.createElement("span"); badge.textContent=t.status==="ready"?"정상":t.status==="missing"?"설치되지 않음":"실행 오류"; const detail=document.createElement("span"); detail.dataset.noTranslate=""; detail.textContent=` · ${t.version??t.error??""} · ${t.executablePath??""}`; node.replaceChildren(badge,detail); } }
      catch(error) { if(active) {node.textContent="확인 실패";toast(String(error),"error");} }
    }));
  };
  host.querySelectorAll<HTMLButtonElement>("[data-pref-tab]").forEach(button=>button.addEventListener("click",()=>{
    host.querySelectorAll<HTMLElement>("[data-pref-section]").forEach(s=>s.hidden=s.dataset.prefSection!==button.dataset.prefTab);
    host.querySelectorAll("[data-pref-tab]").forEach(b=>b.classList.toggle("active",b===button));
  }));
  el<HTMLFormElement>("preferences-form").addEventListener("submit",event=>{
    event.preventDefault();
    void busy(el<HTMLButtonElement>("pref-save"),async()=>{
      const previous=await invoke<AppSettings>("get_app_settings");
      const next: AppSettings={...previous,theme:value("pref-theme"),language:value("pref-language"),startupPage:value("pref-startup"),
        downloadPath:value("pref-path")||null,concurrentDownloads:Number(value("pref-concurrency")),defaultVideoFormat:value("pref-format"),
        defaultResolution:value("pref-resolution"),filenameMode:value("pref-filename"),ytdlpPath:value("pref-ytdlp")||null,
        ffmpegPath:value("pref-ffmpeg")||null,proxyUrl:value("pref-proxy")||null,proxyEnabled:el<HTMLInputElement>("pref-proxy-enabled").checked};
      await invoke("save_app_settings",{settings:next}); onSaved(next); feedback("설정을 저장했습니다.");
      if(next.ytdlpPath!==previous.ytdlpPath||next.ffmpegPath!==previous.ffmpegPath) await checkTools();
    });
  });
  el<HTMLButtonElement>("pref-check-tools").onclick=event=>void busy(event.currentTarget as HTMLButtonElement,checkTools);
  el<HTMLButtonElement>("pref-install").onclick=event=>void busy(event.currentTarget as HTMLButtonElement,async()=>{
    feedback("도구 설치 및 버전 확인 중…");
    const result=await invoke<string>("install_or_update_tools");
    const s=await invoke<AppSettings>("get_app_settings");set("pref-ytdlp",s.ytdlpPath);set("pref-ffmpeg",s.ffmpegPath);
    feedback(result);await checkTools();
  });
  el<HTMLButtonElement>("pref-network-check").onclick=event=>void busy(event.currentTarget as HTMLButtonElement,async()=>{
    feedback("연결 확인 중…");
    const r=await invoke<{connected:boolean;elapsedMs:number;message:string}>("check_network");
    feedback(`${r.message} (${r.elapsedMs} ms)`,!r.connected);
  });
  el<HTMLButtonElement>("pref-clear").onclick=async event=>{
    const button=event.currentTarget as HTMLButtonElement;
    if(!await confirmDialog({
      title:"다운로드 기록 삭제",
      message:"다운로드 기록을 모두 삭제합니다. 저장된 파일은 유지됩니다.",
      confirmLabel:"기록 삭제",
      danger:true
    }))return;
    void busy(button,async()=>{const count=await invoke<number>("clear_download_history");feedback(`${count}개 기록을 삭제했습니다.`);});
  };
  el<HTMLButtonElement>("pref-license-open").onclick=event=>void busy(event.currentTarget as HTMLButtonElement,async()=>{
    const text=await invoke<string>("get_license_text",{name:value("pref-license")});
    const node=el("pref-license-text"); node.textContent=text; node.hidden=false;
  });
  el<HTMLButtonElement>("pref-history").onclick=openHistory;
  void invoke<AppSettings>("get_app_settings").then(s=>{if(active){fill(s);el<HTMLButtonElement>("pref-save").disabled=false;}}).catch(error=>feedback(String(error),true));
  void invoke<SystemInfo>("get_system_info").then(s=>{if(active){el("pref-data-dir").textContent=s.appDataDir;el("pref-system").textContent=`${s.os} · ${s.arch}`;}}).catch(error=>feedback(String(error),true));
  void invoke<string>("get_app_version").then(v=>{if(active)el("pref-version").textContent=v}).catch(error=>feedback(String(error),true));
  void invoke<string>("get_open_source_notices").then(v=>{if(active)el("pref-notices").textContent=v}).catch(error=>feedback(String(error),true));
  void checkTools();
  return ()=>{active=false;cleanupUpdater()};
}
