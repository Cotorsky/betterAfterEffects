// RE:Vision queue scheduling for the AE 27 scripting host. No project is saved.
(function () {
    var profiles={"ColorGeniusGrade":[3,"1735423343",1,1,"Color Genius",0],"DE:Fluctuate":[0,0,1,1,"DEFlicker Auto Levels",0],"DE:Flicker":[7,"1969713269",1,1,"DEFlicker High Speed",0],"DE:FlickerRollingBands":[8,"1969713269",1,1,"DEFlicker Rolling Bands",0],"DEFlickerTimeLapse":[7,"1969713269",1,1,"DEFlicker Time Lapse",0],"DE:Noise_FrameAverage":[8,"1969713269",1,1,"DE:Noise Frame Average",0],"DE:Noise":[7,"1969713269",1,1,"DE:Noise",0],"ReelSmart Deinterlacer":[0,0,1,1,"FieldsKit Deinterlacer",0],"ReelSmart Pulldown":[0,0,1,1,"FieldsKit Pulldown",0],"ReelSmart Reinterlacer":[0,0,1,1,"FieldsKit Reinterlacer",0],"RFX Soft Edge Mask":[0,0,1,0,"PV Feather",0],"REFill Alpha":[0,0,0,1,"RE:FILL Alpha",0],"ReFill AreaFill":[0,0,0,1,"RE:FILL Area Fill",0],"RE:Fill FrameBorder":[0,0,0,1,"RE:FILL Frame Borders",0],"RE:FILL Choke":[0,0,0,1,"RE:FILL Choke",0],"RE:FILL GrowShrink":[0,0,0,1,"RE:FILL GrowShrink",0],"RE:Fill Offset":[0,0,1,1,"RE:FILL Offset",0],"RE:Fill Blend":[0,0,1,1,"RE:FILL Seamless Blend",0],"ReelSmart Morph2":[9,"20001",1,1,"RE:Flex Morph",0],"ReelSmart Moving Morph":[9,"20001",0,1,"RE:Flex Motion Morph",1],"ReelSmart Morph":[8,"20001",0,1,"RE:Flex Warp",0],"GradeContrast":[0,0,0,1,"RE:Grade Contrast Enhance",0],"ColorAwesome":[0,0,0,1,"RE:Grade Correct",0],"RE:Match Defringe":[0,0,0,1,"RE:Grade Fringes",0],"ColorContrast":[0,0,0,1,"RE:Grade HDR Merge",0],"HaldClutGen":[0,0,0,1,"RE:Grade Color Admin",0],"ColorNormalize":[0,0,0,1,"RE:Grade Normalize",0],"RE:Lens Chromatic Aberration":[0,0,0,1,"RE:Lens Chromatic Aberration",0],"RE:Lens Defish":[7,"1969713269",0,1,"RE:Lens Ultra-Wide",0],"RE:Lens FromLatLong":[7,"1969713269",1,1,"RE:Lens From LatLong",0],"RE:Lens +Mirrors":[7,"1969713269",0,1,"RE:Lens Curved Mirrors",0],"RE:Lens Reframe":[7,"1969713269",0,1,"RE:Lens Reframe",1],"RE:Lens Set Bounds":[0,0,0,1,"RE:Lens Set Bounds",0],"RE:Lens Other Cases":[7,"1969713269",1,1,"RE:Lens Superfish",0],"RE:Lens ToLatLong":[7,"1969713269",1,1,"RE:Lens To LatLong",0],"RE:Map Displace":[7,"1969713269",0,1,"RE:Map Displace",0],"RE:Map Distort":[7,"1969713269",0,1,"RE:Map Distort",0],"UV Inverse Mapper":[7,"1969713269",0,1,"RE:Map Inverse UV",1],"RE:Map Planar":[7,"1969713269",1,1,"RE:Map Planar",0],"RE:Map Transform":[21,"1969713269",0,1,"RE:Map Transform",0],"UV Mapper Pete":[7,"1969713269",0,1,"RE:Map UV ",0],"ColorUnmanaged":[0,0,1,1,"RE:Match Basic",0],"ColorSelective":[0,0,1,1,"RE:Match Color",0],"ColorStereoMatch":[0,0,0,1,"RE:Match Stereo",0],"REZUPresize":[7,"1969713269",0,1,"REZUP Resize",0],"REZUP":[7,"1969713269",0,1,"REZUP Enhance",0],"RS Motion Blur Pro Vectors 3.x":[7,"0006",0,1,"RSMB Pro Vectors",0],"RS Motion Blur Pro A 3.x":[7,"0094",1,1,"RSMB Pro",0],"Smart Motion Blur 3.x":[10,"0005",1,1,"RSMB",0],"Shade Normals":[0,0,0,1,"Shade Normals 5",0],"SHAdE SHApE":[0,0,0,1,"Shade Shape 5",0],"SKSmoother":[0,0,0,1,"SK Diffusion",0],"SK Directional Splines":[0,0,0,1,"SK Directional With Splines",0],"SKDirectional":[0,0,0,1,"SK Directional Per Pixel",0],"SKFrameAccumulate":[0,0,1,1,"SK Frame Accumulate",0],"SKGaussianPerPixel":[0,0,0,1,"SK Gaussian Per Pixel",0],"SKSharpen":[0,0,0,1,"SK Sharpen",0],"SKGaussian":[0,0,0,1,"SK Gaussian",0],"SKSmoothAliasing":[0,0,0,1,"SK Staircase Suppress",0],"SKZBlur":[0,0,0,1,"SK ZBlur",0],"Create Motion Vectors 3.x":[8,"0101",1,1,"Motion Vectors: Create",0],"Twixtor 4 Vectors In":[8,"0056",1,1,"Twixtor Pro, Vectors In",1],"Twixtor 45":[8,"10001",1,1,"Twixtor Pro",0],"Twixtor 45 Lite":[8,"0026",1,1,"Twixtor",0],"Video Gogh 3":[7,"1000",1,0,"Video Gogh Pro",0],"Video Gogh":[7,"0010",1,0,"Video Gogh",0]};
    var english=!/^zh/i.test(app.isoLanguage||"");
    function msg(cn,en){return english?en:cn;}
    function fail(cn,en){throw Error(msg(cn,en));}
    function measure(){
        var r={ram:-1,gpu:-1},sys=$.getenv("SystemRoot");
        if(!sys||!/^[A-Za-z]:\\[A-Za-z0-9 _-]+$/.test(sys))return r;
        var bin=sys+"\\System32\\";
        try{
            var v=system.callSystem(bin+'nvidia-smi.exe -i 0 --query-gpu=memory.free --format=csv,noheader,nounits');
            if(/^\s*\d+\s*$/.test(v))r.gpu=parseInt(v,10);
        }catch(ignoredGpu){}
        try{
            var t=system.callSystem(bin+'typeperf.exe "\\Memory\\Available MBytes" "\\Memory\\Committed Bytes" "\\Memory\\Commit Limit" -sc 1');
            var a=/"(\d+)[.,]\d+","(\d+)[.,]\d+","(\d+)[.,]\d+"/.exec(t);
            if(a)r.ram=Math.floor(Math.min(+a[1],(a[3]-a[2])/1048576));
        }catch(ignoredRam){}
        return r;
    }
    function collect(job){
        var seen={},hits={},data={count:0,temporal:0,gpu:0,legacy:0,mem:[],brief:[],names:[],unique:0};
        function inspect(comp,root){
            var key="c"+comp.id;
            if(seen[key])return;
            seen[key]=true;
            for(var j=1;j<=comp.numLayers;j++){
                var layer=comp.layer(j);
                var span=Math.min(comp.duration,layer.outPoint)-Math.max(0,layer.inPoint);
                if(root)span=Math.min(job.timeSpanStart+job.timeSpanDuration,layer.outPoint)-Math.max(job.timeSpanStart,layer.inPoint);
                if(span<=0)continue;
                if(layer.source instanceof CompItem)inspect(layer.source,false);
                var stack=layer.property("ADBE Effect Parade");
                if(!stack||!layer.effectsActive)continue;
                for(var k=1;k<=stack.numProperties;k++){
                    var e=stack.property(k),p=profiles[e.matchName];
                    if(!p||!e.enabled)continue;
                    data.count++;data.temporal+=p[2];if(!p[3])data.legacy++;
                    var id="fx:"+e.matchName;
                    if(!hits[id]){hits[id]=true;data.names.push(p[4]);}
                    if(!p[0])continue;
                    var prop=e.property(p[0]);
                    if(!prop||prop.matchName!==e.matchName+"-"+p[1])continue;
                    var animated=!!prop.numKeys||prop.expressionEnabled;
                    if(prop.value>1||animated){
                        data.gpu++;if(hits[id]!==2){data.unique++;hits[id]=2;}
                    }
                    if(layer.locked||animated||!root||!layer.enabled||layer.isTrackMatte)continue;
                    if(p[5]&&span*comp.frameRate<12.00001&&prop.value===2&&comp.width<=1920&&comp.height<=1080&&layer.width<=1920&&layer.height<=1080){
                        var simple=true;
                        for(var pi=1;pi<=e.numProperties;pi++){
                            var ctrl=e.property(pi);
                            try{if(pi===1||ctrl.propertyValueType===PropertyValueType.NO_VALUE||ctrl.propertyValueType===PropertyValueType.CUSTOM_VALUE)continue;if(ctrl.isModified||ctrl.numKeys>0||ctrl.expressionEnabled){simple=false;break;}}
                            catch(unreadable){simple=false;break;}
                        }
                        if(simple)data.brief.push(prop);
                    }
                    if(e.matchName==="Twixtor 45"||e.matchName==="Twixtor 45 Lite"){
                        var cache=e.property(24);
                        if(cache&&cache.matchName===e.matchName+"-0016"&&cache.value===1&&!cache.numKeys&&!cache.expressionEnabled)data.mem.push(cache);
                    }
                }
            }
        }
        inspect(job.comp,true);
        return data;
    }
    function policy(data,r){
        var gpu=data.gpu>0,low=(gpu&&r.gpu>=0&&r.gpu<8192)||(r.ram>=0&&r.ram<32768);
        var high=(gpu&&r.gpu>=0&&r.gpu<4096)||(r.ram>=0&&r.ram<16384);
        var heavy=data.unique>=5||data.temporal>=4;
        return {cpu:high?15:low?22:gpu?35:50,
                frames:gpu||low||heavy||data.legacy?2:4,
                purge:high?16:low?32:heavy||gpu?48:96,low:low,high:high};
    }
    function info(r){return r<0?"?":String(Math.floor(r/102.4)/10)+" GiB";}
    function choose(data,r,plan){
        var w=new Window('dialog',msg('RE:Vision 多帧导出','RE:Vision multi-frame export'));
        w.orientation="column";w.alignChildren=['fill','top'];w.margins=18;
        w.add('statictext',undefined,msg('效果实例 ','Instances ')+data.count+'     GPU '+data.gpu+msg('     跨帧 ','     Temporal ')+data.temporal);
        w.add('statictext',undefined,msg('可用内存 ','Available RAM ')+info(r.ram)+msg('     主卡剩余 ','     Primary VRAM ')+info(r.gpu));
        w.add('statictext',undefined,'MFR ON     CPU '+plan.cpu+'%'+msg('     并发上限 ','     Frame limit ')+plan.frames+msg('     清理间隔 ','     Purge interval ')+plan.purge);
        var list=w.add('listbox',undefined,data.names);list.preferredSize=[425,119];
        var quick=w.add('checkbox',undefined,msg('短镜头使用 CPU，限校验过的默认配置','Use CPU for short, tested default setups')+' ('+data.brief.length+')');
        quick.enabled=data.brief.length>0;quick.value=false;
        var light=w.add('checkbox',undefined,msg('临时减少 Twixtor 的运动缓存','Temporarily reduce Twixtor motion caching')+' ('+data.mem.length+')');
        light.enabled=data.mem.length>0;light.value=false;
        var note=w.add('statictext',undefined,msg('默认保留原渲染模式。不同模式的画面可能有差异。仅在当前队列项生效，结束后还原设置。','Default keeps current modes. CPU/GPU can differ. Changes are temporary for this queue item.'),{multiline:true});note.preferredSize=[420,40];
        if(plan.high)w.add('statictext',undefined,msg('内存或显存余量偏低，建议先释放资源。','Memory is low. Free resources before rendering.'));
        var row=w.add('group');row.alignment='right';
        row.add('button',undefined,msg('取消','Cancel'),{name:'cancel'});
        row.add('button',undefined,msg('启动队列渲染','Render'),{name:'ok'});
        if(w.show()!==1)return null;
        return {quick:quick.value,light:light.value};
    }
    function render(job,d,plan,mode){
        var prefs=app.preferences,changes=[],params=[],errors=[];
        function set(group,key,v,auto){
            if(!prefs.havePref(group,key))return;
            var old=prefs.getPrefAsLong(group,key);
            if(old!==auto&&old<=v)return;
            changes.push([group,key,old]);prefs.savePrefAsLong(group,key,v);
            if(prefs.getPrefAsLong(group,key)!==v)throw Error(key);
        }
        function update(list,v){
            for(var k=0;k<list.length;k++){
                var prop=list[k];params.push([prop,prop.value]);
                prop.setValue(v);if(prop.value!==v)throw Error(prop.name);
            }
        }
        try{
            set('Concurrent Frame Rendering','Number of Concurrent Frame Renders',plan.frames,-1);
            set('Main Pref Section v2','Pref_PURGE_EVERY_N_FRAMES',plan.purge,0);
            if(mode.quick)update(d.brief,1);
            if(mode.light)update(d.mem,0);
            app.setMultiFrameRenderingConfig(true,plan.cpu);
            app.project.renderQueue.render();
        }finally{
            while(params.length){var p=params.pop();try{p[0].setValue(p[1]);if(p[0].value!==p[1])errors.push(p[0].name);}catch(ep){errors.push(String(ep));}}
            while(changes.length){var c=changes.pop();try{prefs.savePrefAsLong(c[0],c[1],c[2]);if(prefs.getPrefAsLong(c[0],c[1])!==c[2])errors.push(c[1]);}catch(ec){errors.push(String(ec));}}
            if(errors.length)fail("请核对未能还原的设置 "+errors.join(", "),"Check unrestored settings "+errors.join(", "));
        }
        if(job.status!==RQItemStatus.DONE)fail("渲染没有正常结束，请检查队列。","Render incomplete. Check the render queue.");
        return "DONE MFR ON "+plan.cpu+" GPU "+d.gpu+" short "+d.brief.length+" motion "+d.mem.length;
    }
    function main(){
        if(!/^27\./.test(app.version))fail('此版本仅适用于 AE 2027。','This version targets AE 2027.');
        var rq=app.project.renderQueue,job=null;
        if(rq.rendering)fail('队列正在工作。','The queue is busy.');
        for(var j=1;j<=rq.numItems;j++){
            var it=rq.item(j);if(it.status!==RQItemStatus.QUEUED)continue;
            if(job)fail('请只勾选一个队列项。','Queue exactly one item.');
            job=it;
        }
        if(!job||job.numOutputModules!==1)fail('请勾选一个单输出队列项。','Queue one item with a single output.');
        var om=job.outputModule(1),file=om.file;
        if(!file||file.exists||!file.parent.exists||/\[#+\]/.test(file.name)||/\[#+\]/.test(decodeURI(file.name))||om.postRenderAction!==PostRenderAction.NONE)
            fail('请选择新的单文件输出路径，并关闭渲染后操作。','Choose a new movie path and disable post-render actions.');
        var d=collect(job);if(!d.count)fail('没有发现匹配的 RE:Vision 效果。','No matching RE:Vision effect found.');
        var r=measure(),plan=policy(d,r),mode=choose(d,r,plan);
        if(mode)return render(job,d,plan,mode);
        return 'CANCEL';
    }
    return main();
})();
