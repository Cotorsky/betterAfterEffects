/* JSON compatibility for BAE native ExtendScript. Strict input, no eval. */
(function(g){
 if(typeof JSON!=="undefined" && typeof JSON.stringify==="function" && typeof JSON.parse==="function")return;
 function quote(s){
  return '"'+String(s).replace(/[\\"\x00-\x1f\u2028\u2029]/g,function(c){
   if(c=='"')return '\\"';
   if(c=='\\')return '\\\\';
   return '\\u'+('000'+c.charCodeAt(0).toString(16)).slice(-4);
  })+'"';
 }
 function stringify(v,replacer,spacing){
  var pad=typeof spacing=='string'?spacing.substr(0,10):'', i;
  if(typeof spacing=='number')for(i=0;i<Math.min(10,spacing);++i)pad+=' ';
  var stack=[];
  function write(o,k,indent){
   var x=o[k],i,y,keys=[],buf=[],next=indent+pad;
   if(x && typeof x.toJSON==='function')x=x.toJSON(k);
   if(typeof replacer==='function')x=replacer.call(o,k,x);
   if(x===null)return 'null';
   if(typeof x==='boolean')return x?'true':'false';
   if(typeof x==='string')return quote(x);
   if(typeof x==='number')return isFinite(x)?String(x):'null';
   if(typeof x!=='object')return undefined;
   for(i=0;i<stack.length;i++)if(stack[i]===x)throw new TypeError('JSON cycle');
   stack.push(x);
   var arr=x instanceof Array;
   if(arr) {
    for(i=0;i<x.length;i++){y=write(x,String(i),next);buf.push(y===undefined?'null':y);}
   } else {
    if(replacer instanceof Array)keys=replacer;
    else for(var prop in x)if(Object.prototype.hasOwnProperty.call(x,prop))keys.push(prop);
    for(i=0;i<keys.length;i++){
     y=write(x,keys[i],next);
     if(y!==undefined)buf.push(quote(keys[i])+(pad?': ':':')+y);
    }
   }
   stack.pop();
   var inner=pad && buf.length?'\n'+next+buf.join(',\n'+next)+'\n'+indent:buf.join(',');
   return (arr?'[':'{')+inner+(arr?']':'}');
  }
  return write({'':v},'','');
 }
 function parse(input,reviver){
  var s=String(input),i=0;
  function fail(){throw new SyntaxError('Invalid JSON at '+i)}
  function skip(){while(i<s.length && ' \t\n\r'.indexOf(s.charAt(i))>=0)i++;}
  function str(){
   var out='',ch,c,hex,esc={'"':'"','\\':'\\','/':'/','b':'\b','f':'\f','n':'\n','r':'\r','t':'\t'};
   if(s.charAt(i++)!='"')fail();
   while(i<s.length){
    ch=s.charAt(i++);
    if(ch=='"')return out;
    if(ch=='\\'){
     c=s.charAt(i++);
     if(c=='u'){hex=s.substr(i,4);if(!/^[0-9A-Fa-f]{4}$/.test(hex))fail();out+=String.fromCharCode(parseInt(hex,16));i+=4;}
     else if(esc[c]!==undefined)out+=esc[c];else fail();
    }else if(ch.charCodeAt(0)<32)fail();else out+=ch;
   }
   fail();
  }
  function val(depth){
   if(depth>256)fail();
   skip();var c=s.charAt(i),k;
   if(c=='"')return str();
   if(c=='{'||c=='['){
    var arr=c=='[',end=arr?']':'}',o=arr?[]:{};
    i++;skip();if(s.charAt(i)==end){i++;return o;}
    while(i<s.length){
     skip();
     if(arr)o.push(val(depth+1));
     else {k=str();skip();if(s.charAt(i++)!=':')fail();if(k==='__proto__')fail();o[k]=val(depth+1);}
     skip();c=s.charAt(i++);if(c==end)return o;if(c!=',')fail();
    }
    fail();
   }
   var m=/^(true|false|null|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?)/.exec(s.substring(i));
   if(!m)fail();i+=m[0].length;
   return m[0]=='true'?true:m[0]=='false'?false:m[0]=='null'?null:Number(m[0]);
  }
  var result=val(0);skip();if(i!=s.length)fail();
  if(typeof reviver!='function')return result;
  function walk(o,k){var x=o[k];if(x&&typeof x=='object')for(var j in x)if(Object.prototype.hasOwnProperty.call(x,j)){var r=walk(x,j);if(r===undefined)delete x[j];else x[j]=r;}return reviver.call(o,k,x);}
  return walk({'':result},'');
 }
 g.JSON={parse:parse,stringify:stringify};
})($.global);

(function (root) {
 var probe=new Panel(),group=probe.add("group"),orig=Panel.prototype.add;
 function dim(w,h){var a=[w,h];a.width=w;a.height=h;return a}
 function rect(w,h){var a=[0,0,w,h];a.left=0;a.top=0;a.right=w;a.bottom=h;a.width=w;a.height=h;return a}
 function apply(c){
  if(!c || !c.type)return c;
  var w=c.parent?28:370, h=c.parent?28:190;
  if(c.type==="group"){w=284;h=38}
  if(!c.windowBounds)c.windowBounds=rect(w,h);
  if(c.children)for(var j=0;j<c.children.length;j++)apply(c.children[j]);
  return c;
 }
 function add(){return apply(orig.apply(this,arguments))}
 Window.prototype.add=Panel.prototype.add=add;
 if(group.constructor && group.constructor.prototype!==Object.prototype)group.constructor.prototype.add=add;
 apply(root);
})(this);


/* Give long read-only ScriptUI controls a bounded page view on BAE.
   The text, checkbox and original actions all remain under the panel's control. */
(function(){
 var original=Window.prototype.show;
 function paginate(field) {
   var host=field.parent, value=String(field.text);
   var pages=[],start=0,at=0;
   while(start<value.length){
    var end=Math.min(start+920,value.length);
    if(end<value.length){
      var stop=value.lastIndexOf(' ',end);
      if(stop>start+700)end=stop+1;
    }
    var line=0;
    for(var j=start;j<end;j++)if(value.charAt(j)=='\n' && ++line==12){end=j+1;break}
    pages.push(value.substring(start,end));start=end;
   }
   if(pages.join('')!==value)throw new Error("Page view failed to retain original text");
   field.preferredSize=[736,352];host.preferredSize=[755,500];
   var nav=host.add("group");
   nav.orientation='row';
   var back=nav.add('button',undefined,'< Previous');
   var num=nav.add('statictext',undefined,'Page');
   var next=nav.add('button',undefined,'Next >');
   function draw(){
    field.text=pages[at];num.text='Page '+(at+1)+' / '+pages.length;
    next.enabled=at<pages.length-1;back.enabled=at>0;
   }
   back.onClick=function(){if(at>0){at--;draw()}};
   next.onClick=function(){if(at<pages.length-1){at++;draw()}};
   field.baePages=true;draw();
   return function(){field.text=value};
 }
 Window.prototype.show=function(){
   var restore=[];
   function visit(c){
    if(c.type=='edittext' && !c.baePages && c.properties && c.properties.multiline && c.properties.readonly && String(c.text).length>1200)restore.push(paginate(c));
    if(c.children)for(var i=0;i<c.children.length;i++)visit(c.children[i]);
   }
   visit(this);
   try{return original.apply(this,arguments);}finally{for(var i=0;i<restore.length;i++)restore[i]();}
 };
})();

/* BAE 0.2.5 for Windows passes the whole command through cmd as one argv
   value. Rust escapes embedded quotes, which then reach cmd literally.
   Normalize only an already space-free file, a switch and a web argument.
   Preserve the original program, argument values and response. */
(function(){
 var invoke=system.callSystem;
 system.callSystem=function(s){
   var cmd=String(s);
   var parts=/^"([A-Za-z]:\\[A-Za-z0-9_.\\-]+\.exe)"\s+(-[A-Za-z0-9_-]+)\s+"(https?:\/\/[A-Za-z0-9_./?&=+,:~-]+)"\s*$/i.exec(cmd);
   if(parts && parts[1].toLowerCase().indexOf(Folder.temp.fsName.toLowerCase()+'\\')===0 && parts[1].indexOf('..')<0){
     cmd=parts[1]+' '+parts[2]+' '+parts[3].replace(/&/g,'^&');
   }
   return invoke.call(this,cmd);
 };
})();

/* BAE's image controls do not paint custom onDraw callbacks.
   Use a native iconbutton for the script's normal/rollover PNG pair.
   The original click handlers stay on the same control. */
(function(){
 var orig=ScriptUI.newImage, images=[], temp=(new Panel()).add('group');
 var proto=temp.constructor.prototype, oldAdd=proto.add;
 ScriptUI.newImage=function(source){
   var r=orig.apply(this,arguments);
   if(typeof source==="string" && /\.png$/i.test(source)){
    var f=new File(source);
    if(f.exists)images.push(f);
   }
   return r;
 };
 proto.add=function(type,bounds,image,props){
   var c=oldAdd.apply(this,arguments);
   if(type==="image" && !image && images.length>=2){
     var normal=images[images.length-2],hot=images[images.length-1];
     if(hot.name===normal.name.replace(/\.png$/i,'_rollover.png')){
       c.type="iconbutton";c.image=orig.call(ScriptUI,normal,undefined,undefined,hot);
       c.preferredSize=[29,29];images=[];
     }
   }
   return c;
 };
})();

(function(){
 var f = new File(new File($.fileName).parent.fsName+'/BAE originals/'+"Explode Shape Layers.jsxbin");
 if(!f.open("r"))throw new Error('Cannot read BAE panel source');
 var script=f.read(); f.close();
 eval(script);
}).call(this);