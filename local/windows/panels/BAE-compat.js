/* Local BAE compatibility for Windows CEP panels. Keep file and process
 * handling inside BAE's existing Node API. No activation or account changes. */
(function () {
  'use strict';
  if (!window.cep_node || !window.require) return;
  const cp=require('child_process'), os=require('os');
  if (!os.hostname) os.hostname=()=>process.env.COMPUTERNAME || 'localhost';
  if (!cp.execFile) cp.execFile=function(file, args, options, callback) {
    if(typeof args==='function'){ callback=args; args=[]; options={}; }
    else if(!Array.isArray(args)){callback=options; options=args;args=[];}
    if(typeof options==='function'){callback=options;options={}}
    options=options||{};
    if(typeof file!=='string' || !file || file.includes('\0') || args.some(x=>typeof x!=='string'||x.includes('\0'))) throw new TypeError('Invalid file or arguments');
    if(options.shell || options.uid!==undefined || options.gid!==undefined) throw new Error('Unsupported execFile options');
    let child,out='',err='',timer,done=false;
    const max=options.maxBuffer || 1048576;
    const encode=str=>options.encoding==='buffer' || options.encoding===null ? Buffer.from(str) : str;
    function complete(error) {
      if(done)return;
      done=true;
      clearTimeout(timer);
      if(typeof callback==='function')callback(error,encode(out),encode(err));
    }
    try{child=cp.spawn(file,args);}
    catch(e){if(typeof callback!=='function')throw e; setTimeout(()=>complete(e),0);return;}
    function stop(code) {
      if(done)return;
      try{child.kill()}catch(_){}
      complete(Object.assign(new Error(code),{code:code,killed:true}));
    }
    for(const stream of ['stdout','stderr'])child[stream].on('data',s=>{
      if(stream==='stdout')out+=s;else err+=s;
      if(out.length>max || err.length>max)stop('ERR_CHILD_PROCESS_STDIO_MAXBUFFER');
    });
    child.on('error',complete);
    child.on('close',code=>complete(Number(code)===0 ? null : Object.assign(new Error('Command failed with exit code '+code),{code:code})));
    if(options.timeout>0) timer=setTimeout(()=>stop('ETIMEDOUT'),options.timeout);
    return child;
  };
  for(const moduleName of ['http','https']){
    const net=require(moduleName), original=net.request;
    net.request=function(){
      const req=original.apply(net,arguments);
      if(!req.setTimeout){
        let timer;
        function clear(){clearTimeout(timer)}
        req.setTimeout=function(ms,cb){
          clear();
          if(typeof cb==='function')this.once('timeout',cb);
          if(ms>0) timer=setTimeout(()=>req.emit('timeout'),ms);
          return this;
        };
        for(const event of ['close','error','response'])req.once(event,clear);
      }
      return req;
    };
    net.get=function(){const req=net.request.apply(net,arguments);req.end();return req;};
  }
})();
