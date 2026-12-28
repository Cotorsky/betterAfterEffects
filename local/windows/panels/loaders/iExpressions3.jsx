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

(function(){
 var f = new File(new File($.fileName).parent.fsName+'/BAE originals/'+"iExpressions3.jsxbin");
 if(!f.open("r"))throw new Error('Cannot read BAE panel source');
 var script=f.read(); f.close();
 eval(script);
}).call(this);