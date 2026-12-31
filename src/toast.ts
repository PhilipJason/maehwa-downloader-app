export type ToastKind = "info" | "success" | "error";

const recent = new Map<string, number>();
let region: HTMLElement | undefined;

const symbols: Record<ToastKind, string> = {
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-8h.01"/>',
  success: '<circle cx="12" cy="12" r="9"/><path d="m8 12 2.5 2.5L16 9"/>',
  error: '<path d="M10.3 4.9 2.8 18a2 2 0 0 0 1.7 3h15a2 2 0 0 0 1.7-3L13.7 4.9a2 2 0 0 0-3.4 0Z"/><path d="M12 9v4m0 4h.01"/>',
};
const headings: Record<ToastKind,string> = { info:"알림", success:"완료", error:"오류" };
function symbol(paths: string) {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths}</svg>`;
}

export function toast(message: string, kind: ToastKind = "info") {
  if (!message.trim()) return;
  const key = `${kind}:${message}`;
  const now = Date.now();
  if (now - (recent.get(key) ?? 0) < 3000) return;
  recent.set(key, now);
  for (const [entry, time] of recent) if (now - time > 10000) recent.delete(entry);
  if (!region?.isConnected) {
    region = document.createElement("div");
    region.className = "toast-region";
    document.body.append(region);
  }
  const item = document.createElement("div");
  item.className = `app-toast toast-${kind}`;
  item.setAttribute("role", kind === "error" ? "alert" : "status");
  const icon = document.createElement("span");
  icon.className = "toast-icon";
  icon.innerHTML = symbol(symbols[kind]);
  icon.setAttribute("aria-hidden", "true");
  const body = document.createElement("div");
  body.className = "toast-body";
  const heading = document.createElement("strong");
  heading.className = "toast-heading";
  heading.textContent = headings[kind];
  const text = document.createElement("div");
  text.className = "toast-text";
  text.textContent = message;
  body.append(heading,text);
  const close = document.createElement("button");
  close.className = "toast-close";
  close.type = "button";
  close.setAttribute("aria-label", "알림 닫기");
  close.innerHTML = symbol('<path d="m6 6 12 12M18 6 6 18"/>');
  let timer: number;
  const dismiss = () => { window.clearTimeout(timer); item.remove(); };
  close.onclick = dismiss;
  item.append(icon, body, close);
  region.append(item);
  while (region.children.length > 5) region.firstElementChild?.remove();
  timer = window.setTimeout(dismiss, kind === "error" ? 9000 : 5000);
}
