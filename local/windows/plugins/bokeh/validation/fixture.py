from pathlib import Path
import sys, os,subprocess,json
base=Path(__file__).parent
exe=Path(os.environ['ProgramFiles'])/'Adobe/Adobe After Effects 2027/Support Files/AfterFX.com'
name=sys.argv[1]
dest=base/name
dest.mkdir()
src=r"""
(function(){
 var dir=__DIR__, trial=__BASE__;
 function say(t){var out=new File(dir+'/status.txt');out.encoding='UTF-8';out.open("a");out.writeln(t);out.close();}
 app.beginSuppressDialogs();
 try{
 say(app.version+" "+$.getenv("COTORSKY_BOKEH_LOG"));
 if(app.project && (app.project.file || app.project.numItems>0))throw Error("unexpected previous project");
 var project=app.project || app.newProject();
 var n=0,fxlist=app.effects;
 for(var i=0;i<fxlist.length;i++){if(fxlist[i].matchName=="CROSSPHERE_Bokeh"){n++;say("fx="+fxlist[i].displayName+" "+fxlist[i].version);}}
 if(n!=1)throw Error("effect count "+n);
 say("importing");
 var im=project.items.addComp("Backdrop",1920,1080,1,2/24,24);
 im.layers.addSolid([0.4,0.3,0.6],"Base",1920,1080,1,2/24);
 for(var n=0;n<9;n++){
 var dot=im.layers.addSolid([0.94,n/9,0.99],"dot"+n,13+n,19,1,2/24);
 dot.property("Position").setValue([200+n*158,310+(n%3)*150]);}
 say("imported");project.bitsPerChannel=16;
 function sample(name,delta,depth){
 var comp=project.items.addComp(name,1920,1080,1,2/24,24);
 var L=comp.layers.add(im);L.name="input";L.outPoint=2/24;
 say("adding effect");var fx=L.property("ADBE Effect Parade").addProperty("CROSSPHERE_Bokeh");
 fx.property(1).setValueAtTime(0,14.5);fx.property(1).setValueAtTime(1/24,17.25);
 if(delta)fx.property(3).setValue(0.3);
 if(depth){var dep=comp.layers.add(im);dep.name='Depth';dep.enabled=false;dep.moveToEnd();fx=comp.layer(1).property("ADBE Effect Parade").property(1);fx.property(13).setValue(2);}
 say(name+" "+fx.numProperties+" "+fx.property(1).name+" "+fx.property(3).value+" depth="+fx.property(13).value);
 }
 sample("Plain",false,false);
 sample("Rounded",true,false);
 sample("Depth",false,true);
 project.save(new File(dir+"/fixture.aep"));
 var q=project.renderQueue;
 for(var u=1;u<=project.numItems;u++){
  var it=project.item(u);
  if((it instanceof CompItem) && /^(Plain|Rounded|Depth)$/.test(it.name)){
   var r=q.items.add(it);
   r.applyTemplate("Best Settings");
   var m=r.outputModule(1);
   m.applyTemplate("TIFF Sequence with Alpha");
   m.file=new File(dir+"/"+it.name+"_[####].tif");
   say("queue "+it.name);
  }
 }
 q.render();say("rendered");
 project.close(CloseOptions.DO_NOT_SAVE_CHANGES);
 say('done');
 }catch(e){say('error '+e+' line '+e.line);}
 app.endSuppressDialogs(false);
 app.exitAfterLaunchAndEval=true;
})();
""".replace('__DIR__',json.dumps(dest.as_posix())).replace('__BASE__',json.dumps(base.as_posix()))
script=dest/'make.jsx'
script.write_text(src,encoding='utf8')
env=dict(os.environ,COTORSKY_BOKEH_LOG=str(dest/'events.tsv'),COTORSKY_BOKEH_TRACE='1')
(dest/'events.tsv').touch()
cmd=[str(exe),'-noui','-m','-s',"$.evalFile('"+script.as_posix()+"')"]
with (dest/'build.log').open('wb') as log:
 p=subprocess.Popen(cmd,env=env,cwd=base,creationflags=0x08000000,stdout=log,stderr=log,stdin=subprocess.DEVNULL)
 print('PID',p.pid,flush=True)
 (dest/'pid').write_text(str(p.pid))
 print(p.wait(timeout=200))
