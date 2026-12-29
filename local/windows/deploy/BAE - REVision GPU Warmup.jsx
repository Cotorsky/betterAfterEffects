// One synthetic frame per active GPU effect in this AE session.
// The normal driver cache stays in place. No preferences, drivers or projects are saved.
(function(){
 var table={"ColorGeniusGrade":[3,"1735423343",1,1,"Color Genius",0],"DE:Fluctuate":[0,0,1,1,"DEFlicker Auto Levels",0],"DE:Flicker":[7,"1969713269",1,1,"DEFlicker High Speed",0],"DE:FlickerRollingBands":[8,"1969713269",1,1,"DEFlicker Rolling Bands",0],"DEFlickerTimeLapse":[7,"1969713269",1,1,"DEFlicker Time Lapse",0],"DE:Noise_FrameAverage":[8,"1969713269",1,1,"DE:Noise Frame Average",0],"DE:Noise":[7,"1969713269",1,1,"DE:Noise",0],"ReelSmart Deinterlacer":[0,0,1,1,"FieldsKit Deinterlacer",0],"ReelSmart Pulldown":[0,0,1,1,"FieldsKit Pulldown",0],"ReelSmart Reinterlacer":[0,0,1,1,"FieldsKit Reinterlacer",0],"RFX Soft Edge Mask":[0,0,1,0,"PV Feather",0],"REFill Alpha":[0,0,0,1,"RE:FILL Alpha",0],"ReFill AreaFill":[0,0,0,1,"RE:FILL Area Fill",0],"RE:Fill FrameBorder":[0,0,0,1,"RE:FILL Frame Borders",0],"RE:FILL Choke":[0,0,0,1,"RE:FILL Choke",0],"RE:FILL GrowShrink":[0,0,0,1,"RE:FILL GrowShrink",0],"RE:Fill Offset":[0,0,1,1,"RE:FILL Offset",0],"RE:Fill Blend":[0,0,1,1,"RE:FILL Seamless Blend",0],"ReelSmart Morph2":[9,"20001",1,1,"RE:Flex Morph",0],"ReelSmart Moving Morph":[9,"20001",0,1,"RE:Flex Motion Morph",1],"ReelSmart Morph":[8,"20001",0,1,"RE:Flex Warp",0],"GradeContrast":[0,0,0,1,"RE:Grade Contrast Enhance",0],"ColorAwesome":[0,0,0,1,"RE:Grade Correct",0],"RE:Match Defringe":[0,0,0,1,"RE:Grade Fringes",0],"ColorContrast":[0,0,0,1,"RE:Grade HDR Merge",0],"HaldClutGen":[0,0,0,1,"RE:Grade Color Admin",0],"ColorNormalize":[0,0,0,1,"RE:Grade Normalize",0],"RE:Lens Chromatic Aberration":[0,0,0,1,"RE:Lens Chromatic Aberration",0],"RE:Lens Defish":[7,"1969713269",0,1,"RE:Lens Ultra-Wide",0],"RE:Lens FromLatLong":[7,"1969713269",1,1,"RE:Lens From LatLong",0],"RE:Lens +Mirrors":[7,"1969713269",0,1,"RE:Lens Curved Mirrors",0],"RE:Lens Reframe":[7,"1969713269",0,1,"RE:Lens Reframe",1],"RE:Lens Set Bounds":[0,0,0,1,"RE:Lens Set Bounds",0],"RE:Lens Other Cases":[7,"1969713269",1,1,"RE:Lens Superfish",0],"RE:Lens ToLatLong":[7,"1969713269",1,1,"RE:Lens To LatLong",0],"RE:Map Displace":[7,"1969713269",0,1,"RE:Map Displace",0],"RE:Map Distort":[7,"1969713269",0,1,"RE:Map Distort",0],"UV Inverse Mapper":[7,"1969713269",0,1,"RE:Map Inverse UV",1],"RE:Map Planar":[7,"1969713269",1,1,"RE:Map Planar",0],"RE:Map Transform":[21,"1969713269",0,1,"RE:Map Transform",0],"UV Mapper Pete":[7,"1969713269",0,1,"RE:Map UV ",0],"ColorUnmanaged":[0,0,1,1,"RE:Match Basic",0],"ColorSelective":[0,0,1,1,"RE:Match Color",0],"ColorStereoMatch":[0,0,0,1,"RE:Match Stereo",0],"REZUPresize":[7,"1969713269",0,1,"REZUP Resize",0],"REZUP":[7,"1969713269",0,1,"REZUP Enhance",0],"RS Motion Blur Pro Vectors 3.x":[7,"0006",0,1,"RSMB Pro Vectors",0],"RS Motion Blur Pro A 3.x":[7,"0094",1,1,"RSMB Pro",0],"Smart Motion Blur 3.x":[10,"0005",1,1,"RSMB",0],"Shade Normals":[0,0,0,1,"Shade Normals 5",0],"SHAdE SHApE":[0,0,0,1,"Shade Shape 5",0],"SKSmoother":[0,0,0,1,"SK Diffusion",0],"SK Directional Splines":[0,0,0,1,"SK Directional With Splines",0],"SKDirectional":[0,0,0,1,"SK Directional Per Pixel",0],"SKFrameAccumulate":[0,0,1,1,"SK Frame Accumulate",0],"SKGaussianPerPixel":[0,0,0,1,"SK Gaussian Per Pixel",0],"SKSharpen":[0,0,0,1,"SK Sharpen",0],"SKGaussian":[0,0,0,1,"SK Gaussian",0],"SKSmoothAliasing":[0,0,0,1,"SK Staircase Suppress",0],"SKZBlur":[0,0,0,1,"SK ZBlur",0],"Create Motion Vectors 3.x":[8,"0101",1,1,"Motion Vectors: Create",0],"Twixtor 4 Vectors In":[8,"0056",1,1,"Twixtor Pro, Vectors In",1],"Twixtor 45":[8,"10001",1,1,"Twixtor Pro",0],"Twixtor 45 Lite":[8,"0026",1,1,"Twixtor",0],"Video Gogh 3":[7,"1000",1,0,"Video Gogh Pro",0],"Video Gogh":[7,"0010",1,0,"Video Gogh",0]};
 var en=!/^zh/i.test(app.isoLanguage||"");
 function msg(c,e){return en?e:c;}
 function stop(c,e){throw new Error(msg(c,e));}
 var project=app.project;
 if(!project||!/^27\./.test(app.version))stop("请在 AE 2027 打开工程。","Open a project in AE 2027.");
 var rq=project.renderQueue;
 if(rq.rendering)stop("队列正在工作。","The queue is busy.");
 var original=[],todo=[],seen={},comps={},target=project.activeItem,activeViewer=app.activeViewer;
 for(var j=1;j<=rq.numItems;j++)if(rq.item(j).status===RQItemStatus.QUEUED)original.push(rq.item(j));
 if(!(target instanceof CompItem)&&original.length===1)target=original[0].comp;
 if(!(target instanceof CompItem))stop("请先激活合成或勾选一条渲染任务。","Activate a comp or queue one item.");
 function scan(c){
  if(comps['c'+c.id])return;
  comps['c'+c.id]=true;
  for(var k=1;k<=c.numLayers;k++){
   var l=c.layer(k);
   if((!l.enabled&&!l.isTrackMatte)||l.outPoint<=0||l.inPoint>=c.duration)continue;
   if(l.source instanceof CompItem)scan(l.source);
   var group=l.property("ADBE Effect Parade");
   if(!group||!l.effectsActive)continue;
   for(var a=1;a<=group.numProperties;a++){
    var fx=group.property(a),id=fx.matchName,s=table[id];
    if(!fx.enabled||!s||!s[0]||seen[id])continue;
    var ctrl=fx.property(s[0]);if(!ctrl||ctrl.matchName!==id+"-"+s[1]||ctrl.value<2)continue;
    seen[id]=true;todo.push([id,s[4],s[0],ctrl.value]);
   }
  }
 }
 scan(target);
 if(!todo.length)return msg("当前合成没有已开启的目标 GPU 效果。","No enabled target GPU effects in this comp.");
 function choose(){
  var win=new Window("dialog",msg("预热当前合成","Warm GPU effects"));
  win.orientation="column";win.alignChildren=["fill","top"];win.margins=16;
  win.add("statictext",undefined,target.name+"    /    "+todo.length+msg(" 种效果"," effects"));
  var list=win.add("listbox",undefined,[],{multiselect:true});list.preferredSize=[410,165];
  for(var n=0;n<todo.length;n++){var v=list.add("item",todo[n][1]);v.selected=n<6;}
  var note=win.add("statictext",undefined,msg("保留 AE 窗口，预热后在同一进程导出。每种效果会渲染一张临时测试图。优先选择常用效果，避免额外占用显存。","Export from this AE session. One temporary frame per selection. Prefer frequently used effects to limit VRAM use."),{multiline:true});
  note.preferredSize=[410,52];var row=win.add('group');row.alignment='right';
  row.add('button',undefined,msg('取消','Cancel'),{name:'cancel'});
  row.add('button',undefined,msg('开始预热','Warm up'),{name:'ok'});
  if(win.show()!==1)return [];
  var pick=[];for(var n=0;n<list.items.length;n++)if(list.items[n].selected)pick.push(todo[n]);
  return pick;
 }
 function available(){
  var s=$.getenv("SystemRoot");
  if(!s||!/^[a-z]:\\[a-z0-9_ -]+$/i.test(s))return -1;
  try{
    var v=system.callSystem(s+'\\System32\\nvidia-smi.exe --query-gpu=memory.free,memory.total --format=csv,noheader,nounits');
    var pattern=/(\d+)\s*,\s*(\d+)/g,match,room=-1,index=0;
    while((match=pattern.exec(v))!==null){
      var value=+match[1]-Math.min(8192,Math.max(2048,Math.ceil(+match[2]/4)));
      if(value<512)return 0;
      if(index++===0)room=value;
    }
    return room;
  }catch(err){return -1;}
 }
 var selected=choose();
 if(!selected.length)return "CANCEL";
 var batchName='BAE_Warm_'+new Date().getTime()+'_'+Math.floor(Math.random()*100000);
 var temp=Folder(Folder.temp.fsName+'/'+batchName);
 if(temp.exists||!temp.create())stop('临时目录不可用。','Temporary folder unavailable.');
 var created=[],solids=[],folder=null,addedFolder=null,originalIds={},job=null,output=[],restore=[],seconds=0;
 for(var q=1;q<=project.numItems;q++)originalIds['x'+project.item(q).id]=1;
 function addBlock(c,name,color,w,h){
  var z=c.layers.addSolid(color,name,w,h,1,2);
  var solid=z.source;solids.push(solid);
  if(!originalIds['x'+solid.parentFolder.id])addedFolder=solid.parentFolder;
  solid.parentFolder=folder;
  return z;
 }
 function reset(){
  if(job){job.remove();job=null;}
  while(created.length)created.pop().remove();
  while(solids.length)solids.pop().remove();
 }
 function clean(){
  var fs=temp.getFiles();
  for(var k=0;k<fs.length;k++)if(fs[k] instanceof File && /^warm_[0-9]+_[0-9]+\.png$/i.test(fs[k].name))fs[k].remove();
  if(temp.getFiles().length===0)temp.remove();
 }
 var first=new Date().getTime();
 try{
  for(j=0;j<original.length;j++)original[j].render=false;
  for(j=1;j<=rq.numItems;j++)if(rq.item(j).status===RQItemStatus.QUEUED)stop('无法隔离原队列。','Cannot isolate the queue.');
  folder=project.items.addFolder(batchName);
  for(var m=0;m<selected.length;m++){
   var room=available();
   if(room>=0&&room<512||room<0&&m>=3){output.push(msg('余量保护已停止后续预热。','Stopped to reserve memory.'));break;}
   var r=selected[m],t0=new Date().getTime();
   var source=project.items.addComp(batchName+'_source',384,216,1,2,24);created.push(source);source.parentFolder=folder;
   // Avoid an old disk-cached frame that would entirely skip GPU setup.
   var salt=(new Date().getTime()+Math.floor(Math.random()*16777216))%16777216;
   addBlock(source,'Field',[(salt%128)/512+.05,(Math.floor(salt/128)%256)/1024+.12,(Math.floor(salt/32768)%256)/1024+.3],384,216);
   var obj=addBlock(source,'Motion',[.87,.43,.18],86,95);
   obj.position.setValueAtTime(0,[60,64]);obj.position.setValueAtTime(1.9,[325,150]);
   obj.rotation.setValueAtTime(0,10);obj.rotation.setValueAtTime(1.9,190);
   var c=project.items.addComp(batchName+'_'+m,384,216,1,2,24);created.push(c);c.parentFolder=folder;
   var l=c.layers.add(source),e=l.property('ADBE Effect Parade').addProperty(r[0]);
   if(!e||e.matchName!==r[0])stop('效果加载失败。','Cannot load the effect.');
   var pp=e.property(r[2]);if(pp.value!==r[3])pp.setValue(r[3]);
   if(r[0]==='Twixtor 45'||r[0]==='Twixtor 45 Lite')e.property(28).setValue(54);
   if(r[0]==='Twixtor 4 Vectors In')e.property(23).setValue(54);
   job=rq.items.add(c);job.timeSpanStart=(8+(first%10))/24;job.timeSpanDuration=1/24;
   job.outputModule(1).applyTemplate('_HIDDEN X-Factor 16');
   job.outputModule(1).file=File(temp.fsName+'/warm_'+m+'_[#####].png');
   job.outputModule(1).postRenderAction=PostRenderAction.NONE;
   job.render=true;
   for(var j=1;j<rq.numItems;j++)if(rq.item(j).status===RQItemStatus.QUEUED)stop('原队列意外激活。','Unexpected active queue item.');
   app.setMultiFrameRenderingConfig(true,25);rq.render();
   if(job.status!==RQItemStatus.DONE||temp.getFiles('warm_'+m+'_*.png').length!==1)stop('预热中断。','GPU warm-up interrupted.');
   seconds=(new Date().getTime()-t0)/1000;
   output.push(r[1]+'  '+seconds.toFixed(2)+' s');
   reset();
  }
 }finally{
  try{reset();}catch(problem){restore.push(String(problem));}
  try{if(folder&&folder.numItems===0)folder.remove();if(addedFolder&&addedFolder.numItems===0&&!originalIds['x'+addedFolder.id])addedFolder.remove();}catch(ignoredFolder){}
  for(var j=0;j<original.length;j++){try{original[j].render=true;if(original[j].status!==RQItemStatus.QUEUED)restore.push('queue');}catch(failure){restore.push(String(failure));}}
  try{if(activeViewer)activeViewer.setActive();}catch(ignoredViewer){}
  clean();
  if(restore.length)stop('请核对临时项目及原队列 '+restore.join(', '),'Check temporary items and queue '+restore.join(', '));
 }
 var summary=output.join('\n')+'\n'+msg('预热总用时 ','Total warm-up ')+((new Date().getTime()-first)/1000).toFixed(2)+' s';
 alert(summary);return summary;
})();
