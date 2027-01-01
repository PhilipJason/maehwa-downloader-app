type ConfirmOptions = {
  title: string;
  message: string;
  confirmLabel: string;
  danger?: boolean;
};

export function confirmDialog(options: ConfirmOptions): Promise<boolean> {
  return new Promise(resolve => {
    const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const dialog = document.createElement("dialog");
    dialog.className = "app-confirm-dialog";
    const heading = document.createElement("h2");
    heading.id = "confirm-dialog-title";
    heading.textContent = options.title;
    const message = document.createElement("p");
    message.id = "confirm-dialog-message";
    message.textContent = options.message;
    dialog.setAttribute("aria-labelledby", heading.id);
    dialog.setAttribute("aria-describedby", message.id);
    const actions = document.createElement("div");
    actions.className = "app-confirm-actions";
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.className = "button secondary";
    cancel.textContent = "취소";
    const accept = document.createElement("button");
    accept.type = "button";
    accept.className = options.danger ? "button confirm-danger" : "button primary";
    accept.textContent = options.confirmLabel;
    let result = false;
    cancel.onclick = () => dialog.close();
    accept.onclick = () => { result = true; dialog.close(); };
    dialog.addEventListener("close", () => {
      dialog.remove();
      if (previousFocus?.isConnected) previousFocus.focus();
      resolve(result);
    }, { once: true });
    actions.append(cancel, accept);
    dialog.append(heading, message, actions);
    document.body.append(dialog);
    dialog.showModal();
    cancel.focus();
  });
}
