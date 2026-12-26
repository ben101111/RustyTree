use super::*;

pub struct Disk{pub root:String,pub remote:bool,pub info:Option<fs::Volume>,pub waiting:bool}

pub enum Event{
    Drives(Vec<fs::Drive>),
    Volume(String,Option<fs::Volume>),
    Update(u64,Progress),
    Done(u64,Result<Index,String>),
    Rows(u64,Result<ResultSet,String>,View),
}

#[derive(Clone)]
pub struct Sender{pub tx:mpsc::SyncSender<Event>,pub hwnd:usize}
impl Sender{
    pub fn send(&self,event:Event){
        if self.tx.send(event).is_ok(){post(self.hwnd as HWND,READY,0,0);}
    }
}

pub struct App{
    pub window:HWND,
    pub controls:[HWND;MAX_CONTROL],
    pub dpi:u32,
    pub font:Font,
    pub disks:Vec<Disk>,
    pub home:bool,
    pub scanning:bool,
    pub paused:bool,
    pub start:Instant,
    pub progress:Progress,
    pub index:Option<Arc<Index>>,
    pub result:ResultSet,
    pub view:View,
    pub back:Vec<View>,
    pub forward:Vec<View>,
    pub task:Arc<Control>,
    pub seq:u64,
    pub sender:Sender,
    pub rx:mpsc::Receiver<Event>,
    pub columns:Vec<(Column,i32)>,
    pub error:String,
    pub exact:bool,
}
impl App{
    pub fn new(window:HWND)->Self{
        // SAFETY: This top-level window has just been created on the UI thread.
        let dpi=unsafe{GetDpiForWindow(window)}.max(96);
        let mut controls=[null_mut();MAX_CONTROL];
        for &(id,label) in BUTTONS{
            controls[id]=child(window,id,"Button",label,BS_PUSHBUTTON as u32);
        }
        let edit=child(window,PATH,"Edit","",ES_AUTOHSCROLL as u32|WS_BORDER);
        controls[PATH]=edit;
        let list=child(window,LIST,"SysListView32","Ergebnisse",LVS_REPORT|LVS_OWNERDATA|LVS_SHOWSELALWAYS);
        controls[LIST]=list;
        send(list,LVM_SETEXTENDEDLISTVIEWSTYLE,0,(LVS_EX_DOUBLEBUFFER|LVS_EX_FULLROWSELECT|LVS_EX_LABELTIP) as isize);
        let font=Font::new((14*dpi/96) as i32,400,"Segoe UI");
        for &w in &controls{if !w.is_null(){send(w,WM_SETFONT,font.0 as usize,0);}}
        let (tx,rx)=mpsc::sync_channel(48);
        let sender=Sender{tx,hwnd:window as usize};
        let drives=sender.clone();
        thread::spawn(move||drives.send(Event::Drives(fs::drives())));
        let sys=std::env::var("SystemDrive").unwrap_or_else(|_|"C:".into());
        caption(edit,&format!("{sys}\\"));
        Self{
            window,controls,dpi,font,disks:vec![],home:true,scanning:false,paused:false,start:Instant::now(),progress:Progress::default(),
            index:None,result:ResultSet::default(),view:View::default(),back:Vec::new(),forward:Vec::new(),
            task:Arc::new(Control::default()),seq:0,sender,rx,columns:vec![],error:String::new(),exact:false
        }
    }
    pub fn ctl(&self,id:usize)->HWND{self.controls[id]}
    pub fn list(&self)->HWND{self.ctl(LIST)}
    pub fn px(&self,n:i32)->i32{(n*self.dpi as i32+48)/96}
    pub fn count(&self)->usize{
        if self.home{self.disks.len()}else if self.scanning{self.progress.rows.len()}else{self.result.rows.len()}
    }
    pub fn set_count(&self){
        send(self.list(),LVM_SETITEMCOUNT,self.count(),LVSICF_NOSCROLL as isize);
        invalidate(self.list());
    }
    pub fn selection(&self)->Vec<usize>{
        let mut r=vec![];
        let mut i=usize::MAX;
        loop{
            let next=send(self.list(),LVM_GETNEXTITEM,i,LVNI_SELECTED as isize);
            if next<0 || next as usize>=self.count(){break}
            i=next as usize;r.push(i);
        }
        r
    }
    pub fn selected_keys(&self)->Vec<u32>{
        self.selection().into_iter().filter_map(|i|self.result.rows.get(i).map(|row|row.key)).collect()
    }
    pub fn select(&self,row:usize,focus:bool){
        let flags=LVIS_SELECTED|if focus{LVIS_FOCUSED}else{0};
        let item=LVITEMW{state:flags,stateMask:flags,..Default::default()};
        send(self.list(),LVM_SETITEMSTATE,row,(&raw const item) as isize);
    }
    pub fn clear(&self){
        let item=LVITEMW{stateMask:LVIS_SELECTED|LVIS_FOCUSED,..Default::default()};
        send(self.list(),LVM_SETITEMSTATE,usize::MAX,(&raw const item) as isize);
    }
    pub fn state(&self)->View{
        let mut s=self.view.clone();
        s.top=send(self.list(),LVM_GETTOPINDEX,0,0) as i32;
        s.selected=self.selected_keys();
        s
    }
    pub fn cancel_previous(&mut self){
        self.task.cancel();
        if self.scanning{
            let old=self.task.clone();
            thread::spawn(move||old.interrupt_io());
        }
        self.seq+=1;
        self.task=Arc::new(Control::default());
    }
    pub fn begin(&mut self,path:PathBuf,part:Option<u32>){
        if path.as_os_str().is_empty(){return}
        self.cancel_previous();
        self.start=Instant::now();
        self.paused=false;
        self.scanning=true;
        self.home=false;
        self.progress=Progress{current:path.clone(),..Progress::default()};
        self.error.clear();
        self.back.clear();
        self.forward.clear();
        self.result=ResultSet::default();
        self.view=View{metric:Metric::Logical,..Default::default()};
        if part.is_none(){self.index=None}
        let old=self.index.clone();
        let c=self.task.clone();
        let out=self.sender.clone();
        let seq=self.seq;
        caption(self.ctl(PATH),&path.to_string_lossy());
        caption(self.ctl(PAUSE),"Pause");
        self.clear();self.set_count();self.layout();self.status();
        focus(self.list());
        thread::spawn(move||{
            let update=|p:&Progress|out.send(Event::Update(seq,p.clone()));
            let result=if let (Some(id),Some(index))=(part,old){
                scan::refresh(&index,id,&c,update)
            }else{scan::scan(&path,&c,update)};
            out.send(Event::Done(seq,result));
        });
    }
    pub fn navigate(&mut self,mut target:View,history:bool){
        if self.scanning{return}
        let Some(index)=self.index.clone()else{return};
        if history{
            self.back.push(self.state());
            self.forward.clear();
            target.selected.clear();target.top=0;
        }
        self.cancel_previous();
        let seq=self.seq;
        let c=self.task.clone();
        let out=self.sender.clone();
        thread::spawn(move||{
            let rows=query::query(&index,&target,&c.stop);
            if !c.cancelled(){out.send(Event::Rows(seq,rows,target));}
        });
    }
    fn receive(&mut self,event:Event){
        match event{
            Event::Drives(drives)=>{
                for drive in drives{
                    if !drive.remote{
                        let root=drive.root.clone();
                        let out=self.sender.clone();
                        thread::spawn(move||{
                            let info=fs::volume(Path::new(&root)).ok();
                            out.send(Event::Volume(root,info));
                        });
                    }
                    self.disks.push(Disk{root:drive.root,remote:drive.remote,info:None,waiting:!drive.remote});
                }
                if self.home{
                    self.set_count();
                    let sys=value(self.ctl(PATH));
                    if let Some(i)=self.disks.iter().position(|d|Path::new(&d.root)==Path::new(&sys)){self.select(i,true)}
                }
            }
            Event::Volume(root,info)=>{
                if let Some(d)=self.disks.iter_mut().find(|d|d.root==root){d.info=info;d.waiting=false}
                if self.home{invalidate(self.list());}
            }
            Event::Update(seq,p) if seq==self.seq=>{
                self.progress=p;
                self.set_count();
                self.status();
            }
            Event::Done(seq,r) if seq==self.seq=>{
                self.scanning=false;
                match r{
                    Ok(index)=>{
                        let metric=index.preferred();
                        self.index=Some(Arc::new(index));
                        self.navigate(View{metric,..View::default()},false);
                    }
                    Err(e)=>{
                        self.error=e;
                        self.home=self.index.is_none();
                        self.set_count();self.layout();self.status();
                        if !self.home{self.navigate(View::default(),false)}
                    }
                }
            }
            Event::Rows(seq,r,view) if seq==self.seq=>{
                match r{
                    Ok(table)=>{
                        self.clear();
                        self.result=table;
                        self.view=view;
                        self.set_count();
                        self.layout();
                        if let Some(i)=self.index.as_deref(){
                            caption(self.ctl(PATH),&i.path(self.view.focus).to_string_lossy());
                        }
                        caption(self.ctl(METRIC),self.view.metric.label());
                        self.restore();
                        self.status();
                        focus(self.list());
                    }
                    Err(e)=>{self.error=e;self.status();}
                }
            }
            _=>{}
        }
    }
    pub fn drain(&mut self){while let Ok(event)=self.rx.try_recv(){self.receive(event)}}
    pub fn restore(&self){
        if self.count()==0{return}
        let mut first=true;
        if !self.view.selected.is_empty(){
            for (i,row) in self.result.rows.iter().enumerate(){
                if self.view.selected.contains(&row.key){
                    self.select(i,first);first=false;
                }
            }
        }
        if first{self.select(0,true)}
        let top=self.view.top.max(0).min(self.count() as i32-1);
        let page=send(self.list(),LVM_GETCOUNTPERPAGE,0,0).max(1) as usize;
        send(self.list(),LVM_ENSUREVISIBLE,(top as usize+page-1).min(self.count()-1),0);
        send(self.list(),LVM_ENSUREVISIBLE,top as usize,0);
    }
    pub fn status(&self){
        let text=if !self.error.is_empty(){self.error.clone()}
        else if self.home{"Laufwerk markieren oder Ordner hier ablegen    ·    Strg+O   Ordner wählen".into()}
        else if self.scanning{
            let p=&self.progress;
            let name=if self.task.cancelled(){"Abbruch angefordert"}else if self.paused{"Pausiert"}else if p.finalizing{"Auswertung"}else{"Analysiere …"};
            format!("{name}    {} Dateien    {} Ordner    {:.1} s    {} Hinweise    {}",number(p.files as u64),number(p.dirs as u64),self.start.elapsed().as_secs_f32(),p.problems,p.current.display())
        }else if let Some(i)=self.index.as_deref(){
            let n=i.node(0);
            let name=if i.cancelled{"Abgebrochen · Teilergebnis"}else if n.incomplete(){"Unvollständig"}else{"Fertig"};
            format!("{name}    {}    {} Dateien    {} Ordner    {:.2} s    {} Hinweise",bytes(n.value(self.view.metric),self.exact),number(n.files as u64),number(n.dirs as u64),i.ended.saturating_sub(i.started) as f64/1e7,i.problems.len())
        }else{"Auswertung …".into()};
        caption(self.ctl(STATUS),&text);
    }
}
