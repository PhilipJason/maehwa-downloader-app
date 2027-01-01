export const filterIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h10m4 0h2M4 17h2m4 0h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/></svg>';
export const searchIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.8"/><path d="m16 16 4.5 4.5"/></svg>';

export function searchFilterMarkup() {
  return `<details class="search-filters" id="search-filters">
    <summary>${filterIcon}<span>고급 필터</span><span class="filter-count" hidden></span><span class="filter-chevron" aria-hidden="true"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m4 6 4 4 4-4"/></svg></span></summary>
    <div class="filter-fields">
      <label>영상 길이<select id="filter-duration"><option value="">전체 길이</option><option value="short">4분 미만</option><option value="medium">4~20분</option><option value="long">20분 초과</option></select></label>
      <label>업로드 기간<select id="filter-period"><option value="">전체 기간</option><option value="week">최근 1주</option><option value="month">최근 1개월</option><option value="year">최근 1년</option></select></label>
      <label>자막<select id="filter-captions"><option value="">전체</option><option value="yes">자막 있음</option></select></label>
      <label>결과 개수<select id="filter-limit"><option value="10">10개</option><option value="20" selected>20개</option><option value="25">25개</option></select></label>
    </div><p class="filter-hint">필터를 선택한 뒤 검색을 실행하면 적용됩니다.</p><button type="button" class="text-button filter-reset" id="filter-reset">필터 초기화</button>
  </details>`;
}

export function readSearchFilters(root:HTMLElement) {
  const value=(id:string)=>root.querySelector<HTMLSelectElement>('#'+id)?.value??'';
  const duration=value('filter-duration'),period=value('filter-period'),captions=value('filter-captions'),limit=Number(value('filter-limit')||20);
  const days:Record<string,number>={week:7,month:30,year:365};
  return {
    duration:duration||null, captions:captions==='yes'?true:null,
    publishedAfter:days[period]?new Date(Date.now()-days[period]*86400000).toISOString():null, limit
  };
}

export function mountSearchFilters(root:HTMLElement) {
  const details=root.querySelector<HTMLDetailsElement>('#search-filters');
  if(!details)return;
  const count=details.querySelector<HTMLElement>('.filter-count')!;
  const update=()=>{
    const fields=Array.from(details.querySelectorAll<HTMLSelectElement>('select'));
    const active=fields.filter(field=>field.value!== (field.id==='filter-limit'?'20':'')).length;
    count.hidden=!active;count.textContent=String(active);
  };
  details.addEventListener('change',update);
  details.querySelector('#filter-reset')?.addEventListener('click',()=>{
    details.querySelectorAll<HTMLSelectElement>('select').forEach(field=>{field.value=field.id==='filter-limit'?'20':'';field.dispatchEvent(new Event('change',{bubbles:true}));});
    update();
  });
  update();
}
