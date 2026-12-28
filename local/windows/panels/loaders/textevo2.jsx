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


(function(){
 var f = new File(new File($.fileName).parent.fsName+'/BAE originals/'+"textevo2.jsxbin");
 if(!f.open("r"))throw new Error('Cannot read BAE panel source');
 var script=f.read(); f.close();
 eval(script);
}).call(this);