const delay = 450;

export function mountTooltips() {
  const bubble = document.createElement("div");
  bubble.className = "app-tooltip";
  bubble.id = "app-tooltip";
  bubble.setAttribute("role", "tooltip");
  bubble.hidden = true;
  document.body.append(bubble);

  let target: HTMLElement | null = null;
  let timer = 0;

  function convert(element: Element) {
    if (!(element instanceof HTMLElement) || !element.hasAttribute("title")) return;
    const title = element.getAttribute("title")?.trim() ?? "";
    if (title) {
      element.dataset.tooltip = title;
      if (!element.hasAttribute("aria-label") && !element.textContent?.trim()) {
        element.setAttribute("aria-label", title);
      }
    } else {
      delete element.dataset.tooltip;
    }
    element.removeAttribute("title");
  }

  function scan(node: Node) {
    if (!(node instanceof Element)) return;
    convert(node);
    node.querySelectorAll("[title]").forEach(convert);
  }

  function hide() {
    window.clearTimeout(timer);
    if (target) {
      const ids = (target.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(id => id && id !== bubble.id);
      if (ids.length) target.setAttribute("aria-describedby", ids.join(" "));
      else target.removeAttribute("aria-describedby");
    }
    target = null;
    bubble.hidden = true;
    bubble.classList.remove("is-visible");
  }

  function position() {
    if (!target?.isConnected) { hide(); return; }
    const rect = target.getBoundingClientRect();
    const width = bubble.offsetWidth, height = bubble.offsetHeight;
    const left = Math.max(8, Math.min(rect.left + (rect.width - width) / 2, window.innerWidth - width - 8));
    const below = rect.bottom + 8;
    const top = below + height <= window.innerHeight - 8 ? below : Math.max(8, rect.top - height - 8);
    bubble.style.left = `${left}px`;
    bubble.style.top = `${top}px`;
  }

  function show(element: HTMLElement, immediate: boolean) {
    if (element === target) return;
    hide();
    target = element;
    timer = window.setTimeout(() => {
      if (!element.isConnected || target !== element || !element.dataset.tooltip) return;
      bubble.textContent = element.dataset.tooltip;
      bubble.hidden = false;
      const ids = (element.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
      element.setAttribute("aria-describedby", [...new Set([...ids, bubble.id])].join(" "));
      position();
      bubble.classList.add("is-visible");
    }, immediate ? 0 : delay);
  }

  scan(document.body);
  new MutationObserver(records => {
    for (const record of records) {
      if (record.type === "attributes" && record.target instanceof Element) {
        convert(record.target);
        if (record.target === target && !target?.dataset.tooltip) hide();
      }
      for (const node of record.addedNodes) scan(node);
    }
    if (target && !target.isConnected) hide();
  }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["title"] });

  document.addEventListener("pointerover", event => {
    if (event.pointerType === "touch" || !(event.target instanceof Element)) return;
    const element = event.target.closest<HTMLElement>("[data-tooltip]");
    if (element) show(element, false);
    else if (target && !target.contains(event.target)) hide();
  });
  document.addEventListener("pointerout", event => {
    if (target && event.target instanceof Node && target.contains(event.target) &&
        !(event.relatedTarget instanceof Node && target.contains(event.relatedTarget))) hide();
  });
  document.addEventListener("focusin", event => {
    if (event.target instanceof Element) {
      const element = event.target.closest<HTMLElement>("[data-tooltip]");
      if (element && element.matches(":focus-visible")) show(element, true);
    }
  });
  document.addEventListener("focusout", hide);
  document.addEventListener("pointerdown", hide, true);
  document.addEventListener("scroll", hide, true);
  document.addEventListener("keydown", event => { if (event.key === "Escape") hide(); });
  window.addEventListener("resize", hide);
  window.addEventListener("blur", hide);
}
