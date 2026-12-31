export function finishStartupSplash() {
  const splash=document.querySelector<HTMLElement>("#startup-splash");
  const app=document.querySelector<HTMLElement>("#app");
  if(!splash){if(app)app.inert=false;return}
  const minimumVisibleMs=650;
  const delay=Math.max(0,minimumVisibleMs-performance.now());
  window.setTimeout(()=>{
    splash.classList.add("is-leaving");
    const remove=()=>{
      if(!splash.isConnected)return;
      splash.remove();if(app)app.inert=false;
      // Optional web fonts must never delay the startup screen or app initialization.
      const fonts=document.createElement("link");fonts.rel="stylesheet";
      fonts.href="https://fonts.googleapis.com/css2?family=DM+Sans:wght@400;500;600;700&family=Manrope:wght@400;500;600;700;800&family=Noto+Sans+KR:wght@300;400;500;600;700&display=swap";
      document.head.append(fonts);
    };
    if(window.matchMedia("(prefers-reduced-motion: reduce)").matches){remove();return}
    splash.addEventListener("transitionend",remove,{once:true});
    window.setTimeout(remove,300);
  },delay);
}
