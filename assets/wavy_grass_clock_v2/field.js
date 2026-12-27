'use strict';
const v=document.querySelector('video'), out=document.querySelector('canvas');
const gl=out.getContext('webgl',{alpha:false,antialias:false,depth:false});
const program=gl.createProgram();
function shader(kind,src){
 const sh=gl.createShader(kind);
 gl.shaderSource(sh,src);gl.compileShader(sh);
 if(!gl.getShaderParameter(sh,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(sh));
 gl.attachShader(program,sh);
}
shader(gl.VERTEX_SHADER,`
 attribute vec2 pos;
 varying vec2 uv;
 void main(){gl_Position=vec4(pos,0.,1.);uv=vec2(.5)+pos*vec2(.5,-.5);}
`);
shader(gl.FRAGMENT_SHADER,`
 precision highp float;
 varying vec2 uv;
 uniform sampler2D field,letters;
 uniform vec2 crop;
 uniform float depth,opacity;
 uniform vec3 light;
 float matte(vec2 p){return texture2D(field,p).g;}
 void main(){
  vec2 p=(uv-.5)*crop+.5;
  float y=p.y*1080.;
  vec3 bg=texture2D(field,vec2(p.x,min(y,1079.5)/1312.)).rgb;
  float ink=texture2D(letters,uv).a;
  // Same decoded frame, with eight guard rows between image and matte.
  float visibility=1.;
  if(y>=512.)visibility=0.;
  else if(y>288. && ink>0.){
   vec2 m=vec2(p.x,(1088.+clamp(y-288.,2.,222.))/1312.);
   vec2 s=vec2(1.35/1920.,1.35/1312.);
   visibility=.25*(matte(m+s)+matte(m-s)+matte(m+vec2(s.x,-s.y))+matte(m+vec2(-s.x,s.y)));
   float noise=fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))))-.5;
   visibility=clamp(visibility+noise*.009*4.*visibility*(1.-visibility),0.,1.);
  }
  gl_FragColor=vec4(mix(bg*light,vec3(1.),ink*opacity*mix(1.,visibility,depth)),1.);
 }
`);
gl.linkProgram(program);gl.useProgram(program);
const buf=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,buf);
gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),gl.STATIC_DRAW);
const pos=gl.getAttribLocation(program,'pos');
gl.enableVertexAttribArray(pos);gl.vertexAttribPointer(pos,2,gl.FLOAT,false,0,0);
const uniform=k=>gl.getUniformLocation(program,k);
for(const [i,name] of ['field','letters'].entries()){
 gl.activeTexture(gl.TEXTURE0+i);gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
 for(const key of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])gl.texParameteri(gl.TEXTURE_2D,key,gl.CLAMP_TO_EDGE);
 gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
 gl.uniform1i(uniform(name),i);
}
const settings={height:68,size:100,opacity:84,depth:100,date:true,light:true};
const layer=document.createElement('canvas'),ctx=layer.getContext('2d');
const dateFormat=new Intl.DateTimeFormat('ru-RU',{weekday:'long',day:'numeric',month:'long'});
function layout(){
 const w=out.width=layer.width=Math.round(innerWidth*devicePixelRatio);
 const h=out.height=layer.height=Math.round(innerHeight*devicePixelRatio);
 gl.viewport(0,0,w,h);
 const scale=Math.max(w/1920,h/1080);
 gl.uniform2f(uniform('crop'),w/1920/scale,h/1080/scale);
 const now=new Date(),time=now.toTimeString().slice(0,5);
 const size=Math.min(300*scale*settings.size/100,w*.31);
 const cy=h/2+(50-settings.height)*10.8*scale;
 ctx.textAlign='center';ctx.fillStyle='#fff';
 ctx.font='600 '+size+'px Clock';
 if('letterSpacing' in ctx)ctx.letterSpacing=-size*.042+'px';
 const a=ctx.measureText('08:50'),baseline=cy+(a.actualBoundingBoxAscent-a.actualBoundingBoxDescent)/2;
 ctx.fillText(time,w/2,baseline);
 if(settings.date){
  const date=dateFormat.format(now);
  ctx.font='500 '+size*.125+'px Calendar';
  if('letterSpacing' in ctx)ctx.letterSpacing='0px';
  ctx.globalAlpha=.95;
  ctx.fillText(date[0].toUpperCase()+date.slice(1),w/2,baseline-a.actualBoundingBoxAscent-size*.085);
 }
 gl.activeTexture(gl.TEXTURE1);
 gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,layer);
 gl.uniform1f(uniform('depth'),settings.depth/100);
 gl.uniform1f(uniform('opacity'),settings.opacity/100);
 const t=(now.getHours()+now.getMinutes()/60-13)*Math.PI/12;
 const night=settings.light?(1-Math.cos(t))/2:0,warm=settings.light?Math.pow(Math.sin(t),6):0;
 gl.uniform3f(uniform('light'),1-.24*night+.08*warm,1-.18*night,1-.09*night-.11*warm);
 gl.activeTexture(gl.TEXTURE0);
}
window.wallpaperPropertyListener={
 applyUserProperties(props){for(const k in settings)if(props[k])settings[k]=props[k].value;layout()},
 setPaused(paused){if(paused)v.pause();else v.play().catch(()=>{})}
};
window.onresize=layout;
out.addEventListener('webglcontextrestored',()=>location.reload());
let ready=false;
Promise.all([document.fonts.load('600 300px Clock','09:12'),document.fonts.load('500 38px Calendar','Среда')]).finally(()=>{
 layout();ready=true;let minute=new Date().getMinutes();
 setInterval(()=>{const n=new Date().getMinutes();if(n!==minute){minute=n;layout()}},500);
});
function draw(){
 if(ready&&v.readyState>=2){
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,v);
  gl.drawArrays(gl.TRIANGLES,0,3);
 }
 requestAnimationFrame(draw);
}
draw();
