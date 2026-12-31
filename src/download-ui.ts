import { toast } from "./toast";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type DownloadSnapshot = {
  id:string; title:string; url:string; videoId:string; mediaType:string; format:string;
  resolution:string; status:string; progress:number; speed:string|null; eta:string|null;
  downloadedBytes:number; totalBytes:number|null; outputPath:string|null; error:string|null;
};
type HistoryRow = {
  id:number; title:string; videoId:string|null; outputPath:string|null; mediaType:string|null;
  format:string|null; resolution:string|null; fileSize:number|null; status:string;
  createdAt:string; errorMessage:string|null;
};
type HistoryPage = { rows:HistoryRow[]; total:number };
type Cleanup = () => void;

const labels:Record<string,string> = {
  queued:"대기 중", preparing:"준비 중", downloading:"다운로드 중",
  completed:"완료", failed:"실패", cancelled:"취소됨",
};
const titleFor = (title:string, id:string|null) =>
  title.includes("\uFFFD") ? "YouTube 동영상 (" + (id ?? "ID 확인 불가") + ")" : title;
const bytes = (value:number) => {
  const units = ["B","KB","MB","GB","TB"];
  let n = Math.max(0,value), i = 0;
  while (n >= 1024 && i < units.length-1) { n /= 1024; i++; }
  return n.toFixed(i ? 1 : 0) + " " + units[i];
};
function element<K extends keyof HTMLElementTagNameMap>(tag:K, cls = "", text = ""):HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  node.className = cls;
  node.textContent = text;
  return node;
}
function button(text:string, action:() => void, cls = "button secondary queue-action") {
  const node = element("button", cls, text);
  node.type = "button";
  node.addEventListener("click", action);
  return node;
}
function empty(host:HTMLElement, title:string, description:string) {
  const box = element("div","empty-state");
  box.append(element("div","empty-icon","◷"),element("h3","",title),element("p","",description));
  host.replaceChildren(box);
}
function parentPath(path:string) {
  const index = Math.max(path.lastIndexOf("\\"),path.lastIndexOf("/"));
  return index === 2 && /^[A-Za-z]:/.test(path) ? path.slice(0,3) : path.slice(0,index) || "/";
}
function fileName(path:string) {
  return path.split(/[\\/]/).pop() || path;
}
function message(error:unknown) {
  const text = String(error);
  return text.length > 400 ? text.slice(0,400) + "…" : text;
}
async function openPath(path:string, folder:boolean) {
  await invoke("open_download_path",{path:folder ? parentPath(path) : path});
}
function notice(host:HTMLElement, text:string, error = false) {
  host.textContent = "";
  if (text) toast(text,error?"error":"success");
}
function meta(type:string|null, format:string|null, resolution:string|null) {
  const quality = !resolution ? "" : type === "audio"
    ? resolution === "0" ? "최고 품질" : resolution.replace(/K$/i,"") + " kbps"
    : resolution === "best" ? "최고 화질" : resolution + "p";
  return [type === "audio" ? "오디오" : "동영상",format?.toUpperCase(),quality].filter(Boolean).join(" · ");
}

export function mountQueue(host:HTMLElement, feedback:HTMLElement, onCount?:(count:number)=>void): {refresh:()=>Promise<void>; destroy:Cleanup} {
  let alive = true, busy = false, dirty = false;
  let unlisten:Cleanup|undefined;
  const cards = new Map<string,{node:HTMLElement; status:string; title:HTMLElement; meta:HTMLElement;
    badge:HTMLElement; progress:HTMLProgressElement; stats:HTMLElement; error:HTMLElement; actions:HTMLElement}>();
  const pending = new Set<string>();
  const act = async (id:string, operation:()=>Promise<unknown>) => {
    if (pending.has(id)) return;
    pending.add(id);
    const card = cards.get(id);
    card?.actions.querySelectorAll("button").forEach(b => b.disabled = true);
    try { await operation(); notice(feedback,""); }
    catch (error) { notice(feedback,message(error),true); }
    finally {
      pending.delete(id);
      cards.get(id)?.actions.querySelectorAll("button").forEach(b => b.disabled = false);
      void refresh();
    }
  };
  const draw = (tasks:DownloadSnapshot[]) => {
    if (!alive) return;
    onCount?.(tasks.filter(t => ["queued","preparing","downloading"].includes(t.status)).length);
    if (!tasks.length) {
      cards.clear();
      empty(host,"다운로드 작업이 없습니다","위에서 URL과 옵션을 지정해 대기열에 추가하세요.");
      return;
    }
    if (!cards.size) host.replaceChildren();
    const present = new Set(tasks.map(t => t.id));
    for (const [id,card] of cards) if (!present.has(id)) { card.node.remove(); cards.delete(id); }
    for (const [index,t] of tasks.entries()) {
      let card = cards.get(t.id);
      if (!card) {
        const node = element("article","download-item managed-download");
        const top = element("div","download-item-top");
        const identity = element("div","download-identity");
        const title = element("b"), sub = element("small"), badge = element("span","download-status");
        identity.append(title,sub); top.append(identity,badge);
        const progress = element("progress","download-progress"); progress.max = 100;
        const stats = element("div","download-stats");
        const error = element("p","download-error");
        const actions = element("div","download-actions");
        node.append(top,progress,stats,error,actions);
        card = {node,status:"",title,meta:sub,badge,progress,stats,error,actions};
        cards.set(t.id,card);
      }
      const at = host.children[index];
      if (at !== card.node) host.insertBefore(card.node,at ?? null);
      card.title.textContent = titleFor(t.title,t.videoId);
      card.title.title = card.title.textContent;
      card.meta.textContent = [
        meta(t.mediaType,t.format,t.resolution),
        t.status === "completed" && t.outputPath ? fileName(t.outputPath) : "",
      ].filter(Boolean).join(" · ");
      card.badge.className = "download-status status-" + t.status;
      card.badge.textContent = labels[t.status] ?? t.status;
      const hasProgress = t.status === "downloading" || t.status === "completed";
      card.progress.hidden = !hasProgress;
      card.progress.value = Math.min(100,Math.max(0,t.progress));
      card.progress.setAttribute("aria-label","다운로드 진행률");
      card.stats.hidden = !hasProgress;
      card.stats.textContent = [
        t.progress.toFixed(1) + "%",
        bytes(t.downloadedBytes) + (t.totalBytes ? " / " + bytes(t.totalBytes) : ""),
        t.speed, t.eta ? "남은 시간 " + t.eta : "",
      ].filter(Boolean).join(" · ");
      card.error.hidden = !t.error;
      card.error.textContent = t.error ?? "";
      if (card.status !== t.status) {
        card.status = t.status;
        card.actions.replaceChildren();
        const add = (label:string, command:string, args:Record<string,unknown>) =>
          card!.actions.append(button(label,() => void act(t.id,() => invoke(command,args))));
        if (t.status === "queued") {
          add("위로","move_download",{id:t.id,direction:"up"});
          add("아래로","move_download",{id:t.id,direction:"down"});
          add("취소","cancel_download",{id:t.id});
        } else if (t.status === "preparing" || t.status === "downloading") {
          add("작업 취소","cancel_download",{id:t.id});
        } else {
          if (t.status === "failed" || t.status === "cancelled") add("다시 시도","retry_download",{id:t.id});
          if (t.status === "completed" && t.outputPath) {
            const path = t.outputPath;
            card.actions.append(button("파일 열기",() => void act(t.id,() => openPath(path,false))),
              button("폴더 열기",() => void act(t.id,() => openPath(path,true))));
          }
          add("대기열에서 제거","remove_download",{id:t.id});
        }
        card.actions.querySelectorAll("button").forEach(b => b.disabled = pending.has(t.id));
      }
    }
  };
  async function refresh() {
    if (!alive) return;
    if (busy) { dirty = true; return; }
    busy = true;
    try { draw(await invoke<DownloadSnapshot[]>("get_download_queue")); }
    catch (error) {
      if (alive) {
        notice(feedback,"대기열을 불러오지 못했습니다. " + message(error),true);
        if (!cards.size) empty(host,"대기열을 불러올 수 없습니다","새로 고침을 눌러 다시 시도하세요.");
      }
    } finally {
      busy = false;
      if (dirty) { dirty = false; void refresh(); }
    }
  }
  void listen("download-queue-changed",() => void refresh()).then(stop => {
    if (alive) unlisten = stop; else stop();
  }).catch(() => undefined);
  const timer = window.setInterval(() => void refresh(),5000);
  void refresh();
  return {refresh,destroy:() => { alive = false; clearInterval(timer); unlisten?.(); }};
}

let historySearch = "", historyStatus = "all", historySort = "newest";
function confirmDelete():Promise<boolean> {
  return new Promise(resolve => {
    const dialog = element("dialog","record-dialog");
    const heading = element("h2","","다운로드 기록 삭제");
    const text = element("p","","기록만 삭제합니다. 저장된 미디어 파일은 유지됩니다.");
    const actions = element("div","download-actions");
    const finish = (value:boolean) => { dialog.close(); dialog.remove(); resolve(value); };
    actions.append(button("취소",() => finish(false)),button("기록 삭제",() => finish(true),"button danger"));
    dialog.append(heading,text,actions);
    dialog.addEventListener("cancel",event => { event.preventDefault(); finish(false); });
    document.body.append(dialog); dialog.showModal();
  });
}

export function mountHistory(root:HTMLElement):Cleanup {
  const host = root.querySelector<HTMLElement>("#download-history")!;
  const search = root.querySelector<HTMLInputElement>("#history-search-input")!;
  const sort = root.querySelector<HTMLSelectElement>("#history-sort")!;
  const feedback = root.querySelector<HTMLElement>("#history-feedback")!;
  const more = root.querySelector<HTMLButtonElement>("#history-more")!;
  let alive = true, generation = 0, offset = 0, timer = 0;
  const pending = new Set<number>();
  search.value = historySearch; sort.value = historySort;
  const tabs = Array.from(root.querySelectorAll<HTMLButtonElement>("[data-history-filter]"));
  const selectTabs = () => tabs.forEach(b => {
    const selected = b.dataset.historyFilter === historyStatus;
    b.classList.toggle("selected",selected); b.setAttribute("aria-pressed",String(selected));
  });
  const row = (record:HistoryRow) => {
    const article = element("article","history-item managed-history");
    const copy = element("div","history-copy");
    const title = element("b","",titleFor(record.title,record.videoId));
    title.title = title.textContent ?? "";
    copy.append(title,element("small","",[
      meta(record.mediaType,record.format,record.resolution),
      record.fileSize != null ? bytes(record.fileSize) : "",record.createdAt,
    ].filter(Boolean).join(" · ")));
    if (record.status === "completed" && record.outputPath) {
      copy.append(element("small","history-file-name",fileName(record.outputPath)));
    }
    if (record.errorMessage) copy.append(element("p","download-error",record.errorMessage));
    const right = element("div","history-actions");
    right.append(element("span","download-status status-" + record.status,labels[record.status] ?? record.status));
    const run = async (action:()=>Promise<void>) => {
      if (pending.has(record.id)) return;
      pending.add(record.id); right.querySelectorAll("button").forEach(b => b.disabled = true);
      try { await action(); }
      catch (error) { notice(feedback,message(error),true); }
      finally { pending.delete(record.id); right.querySelectorAll("button").forEach(b => b.disabled = false); }
    };
    if (record.status === "completed" && record.outputPath) {
      const path = record.outputPath;
      right.append(button("파일 열기",() => void run(() => openPath(path,false))),
        button("폴더 열기",() => void run(() => openPath(path,true))));
    }
    if (["completed","failed","cancelled"].includes(record.status)) {
      right.append(button("기록 삭제",() => void run(async () => {
        if (!await confirmDelete()) return;
        await invoke("delete_download_history",{id:record.id});
        notice(feedback,"기록을 삭제했습니다. 저장 파일은 유지됩니다.");
        await load(false);
      }),"button secondary queue-action delete-record"));
    }
    article.append(copy,right); return article;
  };
  async function load(append:boolean) {
    const token = ++generation;
    if (!append) { offset = 0; host.innerHTML = '<div class="loading-state"><span class="spinner"></span> 기록 불러오는 중</div>'; }
    more.disabled = true;
    try {
      const page = await invoke<HistoryPage>("query_download_history",{
        search:historySearch,status:historyStatus,sort:historySort,offset,
      });
      if (!alive || token !== generation) return;
      if (!append) host.replaceChildren();
      if (!page.total) empty(host,"표시할 기록이 없습니다",
        historySearch || historyStatus !== "all" ? "검색어나 상태 필터를 바꿔 보세요." : "다운로드 결과가 이곳에 표시됩니다.");
      page.rows.forEach(record => host.append(row(record)));
      offset += page.rows.length;
      more.hidden = offset >= page.total;
      const count = root.querySelector<HTMLElement>("#history-count");
      if (count) count.textContent = "전체 " + page.total.toLocaleString() + "개";
    } catch (error) {
      if (alive && token === generation) { notice(feedback,"기록을 불러오지 못했습니다. " + message(error),true); if (!append) empty(host,"기록 조회 실패","다시 시도해 주세요."); }
    } finally { if (token === generation) more.disabled = false; }
  }
  search.addEventListener("input",() => {
    historySearch = search.value.trim(); clearTimeout(timer); ++generation;
    timer = window.setTimeout(() => void load(false),250);
  });
  sort.addEventListener("change",() => { historySort = sort.value; void load(false); });
  tabs.forEach(b => b.addEventListener("click",() => {
    historyStatus = b.dataset.historyFilter ?? "all"; selectTabs(); void load(false);
  }));
  more.addEventListener("click",() => void load(true));
  root.querySelector("#refresh-history")?.addEventListener("click",() => void load(false));
  selectTabs(); void load(false);
  return () => { alive = false; clearTimeout(timer); generation++; };
}
