//! Native app shell. The UI thread owns every HWND. Background workers pass
//! immutable results through a bounded channel, identified by generation number.
use std::{cell::RefCell,path::{Path,PathBuf},ptr::{null,null_mut},sync::{Arc,mpsc},thread,time::Instant};
use tiefgang::{
    PRODUCT, fs, model::{Index,Metric,NONE}, scan::{self,Control,Progress},
    query::{self,Column,Mode,View,ResultSet},format::{bytes,date,number,share}
};
use windows_sys::Win32::{
    Foundation::*,Graphics::Gdi::*,System::{Com::*,LibraryLoader::GetModuleHandleW},
    UI::{Controls::*,HiDpi::*,Input::KeyboardAndMouse::*,Shell::*,WindowsAndMessaging::*},
};

mod native;
use native::*;
mod app;
use app::*;
mod table;
mod actions;

const PATH:usize=1;
const LIST:usize=2;
const GO:usize=3;
const BROWSE:usize=4;
const MENU:usize=5;
const STATUS:usize=6;
const METRIC:usize=7;
const BACK:usize=8;
const FORWARD:usize=9;
const UP:usize=10;
const TREE:usize=11;
const LARGEST:usize=12;
const REFRESH:usize=13;
const PAUSE:usize=14;
const STOP:usize=15;
const HOME:usize=16;
const EXACT:usize=17;
const MAX_CONTROL:usize=64;
const BUTTONS:&[(usize,&str)]=&[(BACK,"←"),(FORWARD,"→"),(UP,"↑"),(BROWSE,"Ordner …"),(GO,"Analysieren"),(METRIC,"Größe"),(MENU,"…"),(TREE,"Ordner"),(LARGEST,"Größte Dateien"),(REFRESH,"Aktualisieren"),(PAUSE,"Pause"),(STOP,"Abbrechen"),(STATUS,"Bereit")];
const READY:u32=WM_APP+1;

thread_local!{static STATE:RefCell<Option<App>>=const{RefCell::new(None)};}
fn access<T>(f:impl FnOnce(&mut App)->T)->Option<T>{
    // Never hand out two mutable aliases on nested Win32 callbacks.
    STATE.with(|slot|slot.try_borrow_mut().ok()?.as_mut().map(f))
}
fn notify(a:&mut App,l:isize)->isize{
    // SAFETY: Notifications come from our Unicode list. Each code determines
    // the documented structure. Text is copied up to cchTextMax including NUL.
    unsafe{
        let header=&*(l as *const NMHDR);
        if header.hwndFrom!=a.list(){return 0}
        match header.code{
            LVN_GETDISPINFOW=>{
                let d=&mut *(l as *mut NMLVDISPINFOW);
                if d.item.mask&LVIF_TEXT!=0 && !d.item.pszText.is_null() && d.item.cchTextMax>0
                    && let Some(&(col,_))=a.columns.get(d.item.iSubItem as usize){
                    let text=a.cell(d.item.iItem as usize,col);
                    let dest=std::slice::from_raw_parts_mut(d.item.pszText,d.item.cchTextMax as usize);
                    let mut len=0;
                    for c in text.encode_utf16().take(dest.len()-1){dest[len]=c;len+=1;}
                    dest[len]=0;
                }
            }
            NM_DBLCLK|NM_CLICK=>{
                let d=&*(l as *const NMITEMACTIVATE);
                if d.iItem>=0{
                    if header.code==NM_DBLCLK{a.open(Some(d.iItem as usize))}
                    else{a.click(d.iItem as usize,d.ptAction.x)}
                }
            }
            LVN_COLUMNCLICK=>{
                let d=&*(l as *const NMLISTVIEW);a.sort(d.iSubItem as usize);
            }
            _=>{}
        }
        0
    }
}
unsafe extern "system" fn procedure(w:HWND,msg:u32,wp:usize,lp:isize)->isize{
    // SAFETY: Windows calls this only on our registered window class. State is
    // created after CreateWindowExW and dropped after its message loop finishes.
    unsafe{
        let done=match msg{
            WM_DESTROY=>{PostQuitMessage(0);Some(0)}
            WM_SIZE if wp!=SIZE_MINIMIZED as usize=>access(|a|{a.layout();0}),
            WM_COMMAND=>access(|a|{if wp>>16==0{a.act(wp&0xffff);}0}),
            WM_NOTIFY if lp!=0=>access(|a|notify(a,lp)),
            WM_DROPFILES=>{
                if let Some(path)=drop_path(wp as HDROP){access(|a|a.begin(path,None));}
                Some(0)
            }
            READY=>access(|a|{a.drain();0}),
            _=>None,
        };
        done.unwrap_or_else(||DefWindowProcW(w,msg,wp,lp))
    }
}
pub fn run(){
    // SAFETY: This thread is the UI thread throughout its COM apartment. All
    // strings and the class remain alive during registration and creation.
    unsafe{
        let com=CoInitializeEx(null(),COINIT_APARTMENTTHREADED as u32)>=0;
        InitCommonControlsEx(&INITCOMMONCONTROLSEX{dwSize:size_of::<INITCOMMONCONTROLSEX>() as u32,dwICC:ICC_LISTVIEW_CLASSES|ICC_STANDARD_CLASSES});
        let instance=GetModuleHandleW(null());
        let class=wide("TiefgangMainWindow");
        let wc=WNDCLASSEXW{
            cbSize:size_of::<WNDCLASSEXW>() as u32,lpfnWndProc:Some(procedure),
            hInstance:instance,hIcon:LoadIconW(instance,1 as *const u16),
            hCursor:LoadCursorW(null_mut(),IDC_ARROW),hbrBackground:(COLOR_WINDOW+1) as HBRUSH,
            lpszClassName:class.as_ptr(),..Default::default()
        };
        RegisterClassExW(&wc);
        let mut work=RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA,0,(&raw mut work).cast(),0);
        let scale=GetDpiForSystem() as i32;
        let width=(1100*scale/96).min(work.right-work.left).max(400);
        let height=(710*scale/96).min(work.bottom-work.top).max(310);
        let w=CreateWindowExW(WS_EX_ACCEPTFILES,class.as_ptr(),wide(PRODUCT).as_ptr(),WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,
            (work.left+work.right-width)/2,(work.top+work.bottom-height)/2,width,height,null_mut(),null_mut(),instance,null());
        if w.is_null(){message(null_mut(),&std::io::Error::last_os_error().to_string());return}
        let mut app=App::new(w);
        app.layout();app.status();
        let initial=app.list();
        STATE.with(|s|*s.borrow_mut()=Some(app));
        ShowWindow(w,SW_SHOW);
        UpdateWindow(w);
        focus(initial);
        if let Some(path)=std::env::args_os().nth(1){access(|a|a.begin(PathBuf::from(path),None));}
        let mut msg=MSG::default();
        while GetMessageW(&mut msg,null_mut(),0,0)>0{
            if matches!(msg.message,WM_KEYDOWN|WM_SYSKEYDOWN) && access(|a|a.key(&msg))==Some(true){continue}
            TranslateMessage(&msg);DispatchMessageW(&msg);
        }
        STATE.with(|s|{if let Some(a)=s.borrow_mut().take(){a.task.cancel()}});
        if com{CoUninitialize()}
    }
}
