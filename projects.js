// Store revisions separately, so a failed write never replaces the previous draft.
export function installProjects({new_project,load_project,download,discard,canvas}) {
  const dialog=document.querySelector("#projects");
  const list=dialog.querySelector("section");
  const projectID=()=>crypto.randomUUID?.()??Array.from(crypto.getRandomValues(new Uint32Array(4))).join("-");
  let current=projectID(), dbPromise;
  const database=()=>dbPromise??=new Promise((resolve,reject)=>{
    const request=indexedDB.open("voxamatic-studio",1);
    request.onupgradeneeded=()=>{
      const versions=request.result.createObjectStore("versions",{autoIncrement:true});
      versions.createIndex("project","project");
    };
    request.onsuccess=()=>resolve(request.result);
    request.onerror=()=>reject(request.error);
  });
  window.vxWarn=message=>{
    const out=document.querySelector("output");
    out.hidden=false;
    out.textContent=message+"  ×";
    out.onclick=()=>out.hidden=true;
  };
  const unavailable=e=>window.vxWarn("Local backup failed. Download your project. "+e);
  function switchProject(id=projectID()){
    current=id;
    dialog.close();
    canvas.focus();
  }
  async function store(entry){
    const db=await database();
    const tx=db.transaction("versions","readwrite");
    const revisions=tx.objectStore("versions");
    revisions.add(entry);
    const keys=revisions.index("project").getAllKeys(entry.project);
    keys.onsuccess=()=>keys.result.slice(0,-8).forEach(key=>revisions.delete(key));
    tx.onabort=()=>unavailable(tx.error);
    tx.oncomplete=()=>canvas.dataset.backup=String(entry.time);
  }
  window.vxSaveDraft=(view,title,manual,icon)=>{
    // The WASM view expires when the host call returns.
    const data=view.slice();
    title=title.trim()||"Untitled";
    if(manual)download(data,title.replace(/[^a-z0-9_-]/gi,"_").slice(0,80)+".vxproject","application/zip");
    store({project:current,title,time:Date.now(),data,icon:icon.slice()}).catch(unavailable);
  };
  dialog.querySelector("[value=close]").onclick=()=>dialog.close();
  dialog.querySelector("[value=open]").onclick=()=>{dialog.close();window.openVx()};
  for(const button of dialog.querySelectorAll("[data-template]")){
    button.onclick=()=>{
      if(!discard())return;
      new_project(button.dataset.template);
      switchProject();
    };
  }
  window.vxDashboard=async()=>{
    dialog.showModal();
    list.replaceChildren("Loading backups…");
    try{
      const db=await database();
      const seen=new Map();
      const cursor=db.transaction("versions").objectStore("versions").openCursor(null,"prev");
      list.replaceChildren();
      cursor.onsuccess=()=>{
        const c=cursor.result;
        if(!c){
          if(!seen.size)list.textContent="Edits will appear here automatically.";
          return;
        }
        const {title,time,project}=c.value, key=c.primaryKey;
        let card=seen.get(project);
        if(!card){
          card=document.createElement("details");
          const summary=document.createElement("summary");
          summary.textContent=title+"  ·  "+new Date(time).toLocaleString();
          if(c.value.icon){
            const icon=document.createElement("canvas");
            icon.width=icon.height=Math.sqrt(c.value.icon.length/4);
            icon.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(c.value.icon),icon.width),0,0);
            summary.prepend(icon);
          }
          card.append(summary);
          list.append(card);
          seen.set(project,card);
        }
        const restore=document.createElement("button");
        restore.textContent="Open copy · "+new Date(time).toLocaleString();
        restore.onclick=()=>{
          if(!discard())return;
          const get=db.transaction("versions").objectStore("versions").get(key);
          get.onsuccess=()=>{
            try{load_project(get.result.data);switchProject()}
            catch(e){restore.textContent="Could not restore. "+e}
          };
        };
        card.append(restore);
        c.continue();
      };
    }catch(e){list.textContent="Local backups unavailable. "+e}
  };
  for(const option of dialog.querySelectorAll("[data-pref]")){
    const name=option.dataset.pref;
    const apply=()=>document.body.classList.toggle(name,option.checked);
    try{option.checked=localStorage.getItem("vx-"+name)==="true"}catch{}
    apply();
    option.onchange=()=>{apply();try{localStorage.setItem("vx-"+name,option.checked)}catch{}};
  }
  return switchProject;
}
