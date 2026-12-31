export const ACCENTS = [
  ["기본","#d5aa83"],["세이지","#91b397"],["하늘","#83a9cf"],["라벤더","#ad96cf"],
  ["로즈","#d28fa5"],["민트","#75b8aa"],["스칼렛","#e5484d"],["코발트","#4169e1"],
  ["바이올렛","#8b5cf6"],["화이트","#ffffff"],
] as const;
export const defaultAccent = ACCENTS[0][1];
export function applyAccent(color:string) {
  const valid=ACCENTS.some(([,value])=>value===color)?color:defaultAccent;
  document.documentElement.style.setProperty("--user-accent",valid);
  try{localStorage.setItem("maehwa-accent",valid)}catch{/* Storage may be unavailable. */}
}
export function restoreAccent() {
  try{applyAccent(localStorage.getItem("maehwa-accent")??defaultAccent)}catch{applyAccent(defaultAccent)}
}
