// Static interface strings. User-provided titles and paths are left untouched.
const dictionary: Record<string,string> = Object.fromEntries(`
대시보드|Dashboard
찾아보기|Browse
기본값|Default
업데이트 설치|Install update
앱이 종료되고 새 버전 설치가 시작됩니다.|The app will close and installation of the new version will begin.
설치|Install
취소|Cancel
다운로드 기록 삭제|Delete download history
다운로드 기록을 모두 삭제합니다. 저장된 파일은 유지됩니다.|Delete all download history. Saved files will be kept.
기록 삭제|Delete history
검색|Search
다운로드|Downloads
기록|History
미디어 라이브러리|Media Library
설정|Settings
일반|General
로컬 도구|Local tools
네트워크|Network
데이터|Data
정보|About
일반 설정|General settings
다운로드 설정|Download settings
네트워크 설정|Network settings
데이터 관리|Data management
앱 정보|Application information
테마|Theme
앱의 색상 테마를 선택합니다.|Choose the application color theme.
다크|Dark
라이트|Light
시스템 설정 따르기|Follow system
언어|Language
한국어|Korean
인터페이스 표시 언어입니다.|Interface display language.
시작 화면|Startup page
앱 실행 시 표시할 페이지입니다.|Page shown when the app starts.
기본 저장 폴더|Default output folder
비워 두면 Windows 다운로드 폴더를 사용합니다.|Leave empty to use the Windows Downloads folder.
동시 다운로드|Concurrent downloads
실행 중인 작업을 포함한 최대 동시 작업 수입니다.|Maximum number of simultaneous jobs.
기본 영상 형식|Default video format
새 다운로드 폼에 적용됩니다.|Applied to new download forms.
기본 화질|Default quality
새 다운로드의 최대 해상도입니다.|Maximum resolution for new downloads.
자동 파일명|Automatic filename
직접 파일명을 입력하지 않은 경우 적용됩니다.|Used when no filename is entered.
제목과 동영상 ID|Title and video ID
제목만|Title only
동영상 ID만|Video ID only
최고 화질|Best quality
경로를 비우면 앱 전용 도구 또는 PATH에서 검색합니다. FFprobe는 FFmpeg와 같은 폴더에서 확인합니다.|Leave paths empty to search app tools or PATH. FFprobe is checked beside FFmpeg.
상태 확인|Check status
설치 / 업데이트 / 복구|Install / update / repair
프록시 사용|Use proxy
저장된 프록시를 검색, 다운로드 및 도구 설치에 적용합니다.|Apply the saved proxy to search, downloads and tool installation.
프록시 주소|Proxy address
인증정보 없이 HTTP 또는 HTTPS 주소를 입력하세요.|Enter an HTTP or HTTPS address without credentials.
저장된 설정으로 연결 확인|Check saved connection
데이터 저장 위치|Data location
설정, 데이터베이스 및 로그가 저장되는 폴더입니다.|Folder containing settings, database and logs.
다운로드 기록|Download history
완료·실패·취소 기록을 삭제합니다. 실제 파일과 실행 중인 작업은 유지됩니다.|Delete finished, failed and cancelled records. Files and active jobs are kept.
기록 전체 삭제|Clear all history
기록 보기|View history
앱 버전|App version
현재 실행 중인 앱 버전입니다.|Version of the running app.
시스템 정보|System information
운영체제와 CPU 아키텍처입니다.|Operating system and CPU architecture.
오픈소스 고지|Open source notices
설정 저장|Save settings
확인 중|Checking
정상|Ready
설치되지 않음|Not installed
실행 오류|Execution error
설정을 저장했습니다.|Settings saved.
새로 고침|Refresh
완료|Completed
실패|Failed
취소됨|Cancelled
대기 중|Queued
다운로드 중|Downloading
준비 중|Preparing
검색 결과|Search results
검색|Search
관련성순|Relevance
조회수순|View count
업로드 날짜순|Upload date
최고 품질|Best quality
동영상|Video
오디오|Audio
형식|Format
최대 해상도|Maximum resolution
저장 폴더|Output folder
파일명 (선택)|Filename (optional)
동시 작업 수|Concurrent jobs
대기열에 추가|Add to queue
다운로드 추가|Add download
다운로드 대기열|Download queue
파일 열기|Open file
폴더 열기|Open folder
대기열에서 제거|Remove from queue
다시 시도|Retry
취소|Cancel
전체|All
최신순|Newest
오래된 순|Oldest
이름순|Name
크기순|Size
검색으로 돌아가기|Back to search
검색 결과로 돌아가기|Back to results
동영상 설명|Video description
채널명|Channel
업로드 날짜|Upload date
동영상 길이|Duration
조회수|Views
동영상 ID|Video ID
원본 URL|Source URL
다운로드 옵션 선택|Choose download options
최근 검색|Recent searches
전체 삭제|Clear all
최근 활동|Recent activity
빠른 시작|Quick start
검색 결과가 없습니다|No search results
아직 활동이 없습니다|No activity yet
설정 및 로컬 도구 설정을 관리합니다.|Manage application preferences and local tools.
앱 환경과 로컬 도구 설정을 관리합니다.|Manage application preferences and local tools.
테마 전환|Toggle theme
설정 분류|Settings sections
검색 정렬|Search sorting
라이선스 보기|View license
yt-dlp · 구성 요소|yt-dlp dependencies
기본 다운로드 폴더|Default download folder
yt-dlp 실행 파일 경로|yt-dlp executable path
FFmpeg 실행 파일 경로|FFmpeg executable path
설정 저장|Save settings
내 라이브러리|My library
개인 공간|Personal space
더 보기|More
로컬 모드|Local mode
검색어를 입력해 주세요.|Enter a search term.
검색 결과가 없습니다|No search results
검색어를 바꾸거나 철자를 확인해 주세요.|Try a different search term or check the spelling.
미디어 작업과 라이브러리 현황을 한눈에 확인하세요.|View media tasks and library activity.
YouTube에서 영상을 찾고 다운로드할 항목을 살펴보세요.|Find videos on YouTube.
진행 중이거나 대기 중인 작업을 관리합니다.|Manage active and queued jobs.
완료 및 실패한 작업 기록을 확인합니다.|View completed and failed jobs.
다운로드한 미디어 파일을 모아 관리합니다.|Manage downloaded media files.
다운로드 옵션 선택|Choose download options
다운로드 기록을 불러오는 중|Loading download history
다운로드가 허용된 YouTube 동영상의 URL과 옵션을 지정하세요.|Choose a permitted YouTube video URL and options.
진행률은 yt-dlp 프로세스에서 받은 실제 값입니다.|Progress is reported by yt-dlp.
검색어 또는 YouTube URL을 입력해 주세요.|Enter a search term or YouTube URL.
YouTube 검색|YouTube search
URL로 시작|Start with URL
기록 보기|View history
미디어 찾아보기|Browse media
파일명 또는 동영상 ID 검색|Search filename or video ID
기본 다운로드 폴더 사용|Use default download folder
제목 기반 자동 이름|Automatic title
`.trim().split("\n").map(line=>{const i=line.indexOf("|");return [line.slice(0,i),line.slice(i+1)]}));
let language = "ko";
const originals = new WeakMap<Text,{source:string; rendered:string}>();
const attributes = new WeakMap<Element,Map<string,{source:string;rendered:string}>>();
function translateText(node:Text) {
  const value=node.data, old=originals.get(node);
  const source=old && old.rendered===value ? old.source : value;
  const trimmed=source.trim(), translated=language==="en" ? dictionary[trimmed] : undefined;
  const rendered=translated ? source.replace(trimmed,translated) : source;
  originals.set(node,{source,rendered});
  if(value!==rendered) node.data=rendered;
}
function translateElement(el:Element) {
  const saved=attributes.get(el)??new Map();
  for(const name of ["placeholder","aria-label","title","data-tooltip"]) {
    const value=el.getAttribute(name); if(value===null)continue;
    const old=saved.get(name), source=old && old.rendered===value ? old.source : value;
    const rendered=language==="en" ? dictionary[source]??source : source;
    saved.set(name,{source,rendered}); if(value!==rendered)el.setAttribute(name,rendered);
  }
  attributes.set(el,saved);
}
function translateTree(root:Node) {
  if(root instanceof Text){translateText(root);return}
  if(root instanceof Element){if(root.matches("pre,textarea,script,style,[data-no-translate]"))return;translateElement(root)}
  const walker=document.createTreeWalker(root,NodeFilter.SHOW_ELEMENT|NodeFilter.SHOW_TEXT);
  let node:Node|null; while((node=walker.nextNode())) {
    if(node instanceof Element) { if(!node.closest("pre,textarea,script,style,[data-no-translate]"))translateElement(node); }
    else if(node instanceof Text && !node.parentElement?.closest("pre,textarea,script,style,[data-no-translate]"))translateText(node);
  }
}
export function setLanguage(next:string) {
  language=next==="en"?"en":"ko"; document.documentElement.lang=language;
  translateTree(document.body);
}
export function observeLanguage() {
  const observer=new MutationObserver(records=>{
    for(const record of records) {
      if(record.type==="characterData")translateTree(record.target);
      else for(const node of record.addedNodes)translateTree(node);
    }
  });
  observer.observe(document.body,{childList:true,subtree:true,characterData:true});
  return ()=>observer.disconnect();
}
