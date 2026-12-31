type Control = { select:HTMLSelectElement; host:HTMLElement; button:HTMLButtonElement; label:HTMLElement };
const controls = new WeakMap<HTMLSelectElement,Control>();
let open: { control:Control; popup:HTMLElement; index:number } | null = null;
let nextId=0;
const chevron='<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 7.5 5 5 5-5"/></svg>';
const check='<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m4.5 10 3.5 3.5 7.5-8"/></svg>';
function close() {
  if(!open)return;
  open.control.button.setAttribute("aria-expanded","false");
  open.control.button.removeAttribute("aria-activedescendant");
  open.popup.remove();open=null;
}
function position() {
  if(!open)return;
  const {control,popup}=open;
  if(!control.button.isConnected){close();return}
  const rect=control.button.getBoundingClientRect();
  const below=window.innerHeight-rect.bottom-8, above=rect.top-8;
  const flip=below<Math.min(popup.scrollHeight,240)&&above>below;
  const available=Math.max(40,Math.min(280,flip?above:below));
  popup.style.width=`${Math.min(Math.max(rect.width,140),window.innerWidth-16)}px`;
  popup.style.maxHeight=`${available}px`;
  popup.style.left=`${Math.max(8,Math.min(rect.left,window.innerWidth-popup.offsetWidth-8))}px`;
  popup.style.top=`${flip?Math.max(8,rect.top-popup.offsetHeight-4):rect.bottom+4}px`;
}
function highlight(index:number) {
  if(!open)return;
  const options=Array.from(open.popup.querySelectorAll<HTMLElement>("[role=option]"));
  if(!options[index])return;
  open.index=index;
  options.forEach((node,i)=>node.classList.toggle("is-highlighted",i===index));
  open.control.button.setAttribute("aria-activedescendant",options[index].id);
  options[index].scrollIntoView({block:"nearest"});
}
function choose(index:number) {
  if(!open)return;
  const {select,button}=open.control;
  const option=select.options[index];
  if(!option||option.disabled)return;
  const changed=select.selectedIndex!==index;
  select.selectedIndex=index;sync(select);close();button.focus();
  if(changed){select.dispatchEvent(new Event("input",{bubbles:true}));select.dispatchEvent(new Event("change",{bubbles:true}));}
}
function show(control:Control) {
  if(open?.control===control){close();return}
  close();
  const {select,button}=control;
  if(select.disabled)return;
  const popup=document.createElement("div");
  popup.className="custom-select-popup";popup.id=button.id+"-list";
  popup.setAttribute("role","listbox");
  popup.setAttribute("aria-label",button.getAttribute("aria-label")??"옵션");
  Array.from(select.options).forEach((option,index)=>{
    const row=document.createElement("div");
    row.id=popup.id+"-"+index;row.className="custom-select-option";
    row.setAttribute("role","option");row.setAttribute("aria-selected",String(option.selected));
    if(option.disabled)row.setAttribute("aria-disabled","true");
    const text=document.createElement("span");text.textContent=option.text;
    const mark=document.createElement("span");mark.className="select-check";if(option.selected)mark.innerHTML=check;
    row.append(text,mark);
    row.addEventListener("pointermove",()=>{if(!option.disabled)highlight(index)});
    row.addEventListener("mousedown",event=>event.preventDefault());
    row.addEventListener("click",()=>choose(index));
    popup.append(row);
  });
  document.body.append(popup);open={control,popup,index:select.selectedIndex};
  button.setAttribute("aria-expanded","true");position();highlight(Math.max(0,select.selectedIndex));
}
function sync(select:HTMLSelectElement) {
  const control=controls.get(select);if(!control)return;
  control.label.textContent=select.selectedOptions[0]?.text??"";
  control.host.hidden=select.hidden;control.button.disabled=select.disabled;
  if(open?.control===control && (select.hidden||select.disabled))close();
}
export function enhanceDropdowns(root:ParentNode=document) {
  root.querySelectorAll<HTMLSelectElement>("select").forEach(select=>{
    if(controls.has(select)){sync(select);return}
    if(select.multiple||select.size>1)return;
    const host=document.createElement("span");host.className="custom-select";
    const enclosingLabel=select.closest("label");
    select.before(host);
    // An implicit label forwards clicks to its first labelable control.
    // Keep the native select outside it so Windows cannot open its picker.
    if(enclosingLabel)enclosingLabel.after(select);
    else host.append(select);
    select.classList.add("custom-select-native");select.tabIndex=-1;select.setAttribute("aria-hidden","true");
    const button=document.createElement("button");button.type="button";button.id="custom-select-"+(++nextId);
    button.className="custom-select-trigger";button.setAttribute("role","combobox");
    button.setAttribute("aria-haspopup","listbox");button.setAttribute("aria-expanded","false");
    button.setAttribute("aria-controls",button.id+"-list");
    const name=select.getAttribute("aria-label")??select.closest("label")?.querySelector("span")?.textContent??
      select.closest(".pref-row")?.querySelector("b")?.textContent??select.id.replace(/^(pref|download|history)-/,"");
    button.setAttribute("aria-label",name);
    const label=document.createElement("span");label.className="custom-select-label";
    const arrow=document.createElement("span");arrow.className="custom-select-arrow";arrow.innerHTML=chevron;
    button.append(label,arrow);host.append(button);
    const control={select,host,button,label};controls.set(select,control);sync(select);
    button.addEventListener("click",()=>show(control));
    button.addEventListener("keydown",event=>{
      if(event.key==="Escape"){if(open?.control===control){event.preventDefault();close()}return}
      if(event.key==="Tab"){close();return}
      if(event.key==="Enter"||event.key===" "){
        event.preventDefault();if(open?.control===control)choose(open.index);else show(control);return;
      }
      if(!["ArrowDown","ArrowUp","Home","End"].includes(event.key))return;
      event.preventDefault();
      if(open?.control!==control){show(control);return}
      const indices=Array.from(select.options).flatMap((option,i)=>option.disabled?[]:[i]);
      if(!indices.length)return;
      const current=indices.indexOf(open.index);
      const next=event.key==="Home"?0:event.key==="End"?indices.length-1:
        Math.max(0,Math.min(indices.length-1,current+(event.key==="ArrowDown"?1:-1)));
      highlight(indices[next]);
    });
    select.addEventListener("change",()=>sync(select));
    new MutationObserver(()=>sync(select)).observe(select,{childList:true,characterData:true,subtree:true,attributes:true,attributeFilter:["hidden","disabled","selected"]});
  });
}
document.addEventListener("pointerdown",event=>{
  if(open && !open.control.host.contains(event.target as Node) && !open.popup.contains(event.target as Node))close();
});
window.addEventListener("resize",position);
document.addEventListener("scroll",event=>{if(open && !open.popup.contains(event.target as Node))position()},true);
