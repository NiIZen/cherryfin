// The film inside the demo: drawn here from scratch, so there is nothing of anybody else in it.
const FS=`#version 300 es
precision highp float; uniform vec2 R; uniform float T, M; out vec4 O;
float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+1.),f.x),f.y);}
float fbm(vec2 p){float a=.5,s=0.;for(int i=0;i<6;i++){s+=a*n(p);p=mat2(1.6,1.2,-1.2,1.6)*p;a*=.5;}return s;}
const vec2 L=vec2(.62,.232); // the lamp
vec3 sky(vec2 p){
  vec3 low=mix(vec3(.10,.13,.24),vec3(1.0,.46,.25),M), top=mix(vec3(.006,.010,.030),vec3(.10,.15,.38),M);
  float y=clamp(p.y*1.7,0.,1.); vec3 c=mix(low,top,pow(y,.55));
  vec2 g=p*150.; float s=h(floor(g)); vec2 f=fract(g)-.5; c+=step(.985,s)*smoothstep(.28,.0,length(f))*(.35+.65*n(vec2(s*90.,T*1.5)))*(1.-M)*smoothstep(.02,.25,p.y)*1.1;
  vec2 m=p-vec2(-.52,.30); float d=length(m); vec3 mc=mix(vec3(.85,.9,1.),vec3(1.,.8,.55),M);
  float r=M>.5?.0:.036; c+=(mc*(smoothstep(r+.002,r-.002,d)*(.75+.25*fbm(m*50.+3.)))+mc*.05/(d*9.+.12)*.7)*(1.-M);
  if(M>.3){vec2 q=p-vec2(-.30,.035);float e=length(q);c+=vec3(1.,.62,.32)*(smoothstep(.052,.046,e)+.055/(e*2.6+.05))*M*.75;}
  vec2 w=vec2(p.x*1.4/(p.y+.32),1.25/(p.y+.32))+vec2(T*.018,0.); float k=smoothstep(.46,.86,fbm(w*1.25)); vec3 cc=mix(vec3(.07,.09,.15),vec3(.95,.45,.36),M); cc+=mc*.13/(d*3.2+.35); c=mix(c,cc,k*.78*smoothstep(.0,.10,p.y));
  return c;}
float cliff(float x){return .03+.105*smoothstep(.30,.60,x)+.018*fbm(vec2(x*13.,2.))+.03*smoothstep(.75,1.2,x);}
float box(vec2 p,vec2 c,vec2 s){vec2 d=abs(p-c)-s;return max(d.x,d.y);}
float beam(vec2 p){float a=T*.9; float c=cos(a); vec2 d=p-L; float s=0.;
  for(int k=0;k<2;k++){float q=k==0?c:-c; float w=(.035+.05*(1.-abs(q))); vec2 e=vec2(sign(q)*1.,.02); float x=dot(d,normalize(e)); float yy=abs(dot(d,vec2(-normalize(e).y,normalize(e).x)));
    s+=step(0.,x)*smoothstep(1.,.0,yy/(.004+x*w*1.4))*exp(-x*1.1)*pow(abs(q),.6);} return s;}
float flash(){return pow(max(0.,1.-abs(cos(T*.9))),9.);}
void main(){
  vec2 p=(gl_FragCoord.xy-.5*R)/R.y; p*=.96-.012*sin(T*.05); p.x+=.02*sin(T*.07); p.y+=.0025*sin(T*.7); float hz=-.10; vec2 q=vec2(p.x,p.y-hz); vec3 c; 
  if(q.y>0.) c=sky(q); else {
    float z=.075/(-q.y+.0015); vec2 w=vec2(p.x*z*9.,z*9.); float t=T*.55; float e=.06;
    #define S(a) (fbm((a)*vec2(.55,1.)+vec2(t*.5,t*1.1))+.45*fbm((a)*vec2(1.6,2.7)-vec2(t*.9,-t*.8)))
    float a0=S(w); vec2 g=vec2(S(w+vec2(e,0))-a0,S(w+vec2(0,e))-a0)/e; g*=1./(1.+z*.22);
    vec2 r=vec2(p.x+g.x*.10,abs(-q.y*.9+.02+g.y*.17)); vec3 re=sky(r); float fr=mix(.30,.95,exp(q.y*5.5)); vec3 deep=mix(vec3(.004,.012,.026),vec3(.07,.06,.12),M);
    c=mix(deep,re,fr*.82); vec3 mc=mix(vec3(.75,.85,1.),vec3(1.,.62,.32),M); float mx=mix(-.52,-.30,step(.5,M));
    float gl=exp(-pow((p.x-mx)/(.05+(-q.y)*.34),2.)); c+=mc*gl*pow(clamp(a0*.86,0.,1.),7.)*2.6*smoothstep(0.,-.015,q.y);
    c+=mc*pow(clamp(a0*.72,0.,1.),14.)*.55;
    float bw=beam(vec2(p.x,L.y+hz+.01)); c+=vec3(1.,.82,.5)*(flash()*.5+.05)*exp(-abs(p.x-L.x)*4.)*pow(clamp(a0*.86,0.,1.),5.);
    c=mix(c,mix(vec3(.10,.13,.24),vec3(1.,.5,.3),M)*.55,exp(q.y*42.)*.55);
  }
  vec2 l=q; float cl=l.y-cliff(l.x); float lx=l.x-L.x; float w=mix(.026,.0165,clamp((l.y-.13)/.09,0.,1.));
  float lt=0.; vec3 dark=mix(vec3(.012,.016,.028),vec3(.10,.055,.07),M);
  float edge=fbm(l*30.);
  if(cl<0.&&q.y>-.012-.012*edge){ vec3 k=dark*(.7+1.1*edge); k+=mix(vec3(.05,.07,.12),vec3(.5,.22,.14),M)*smoothstep(-.012,0.,cl)*.55; c=k; }
  if(l.y>.12&&l.y<.214&&abs(lx)<w){ float sh=clamp(.5-lx/w*.5,0.,1.); float band=step(.5,fract((l.y-.12)/.047)); vec3 k=mix(vec3(.55,.56,.6),vec3(.50,.10,.10),band)*mix(.10+.34*sh*sh,.28+.75*sh*sh,M); float wy=fract((l.y-.13)*24.); if(abs(lx)<.0028&&abs(wy-.5)<.16)k=vec3(1.,.72,.35); c=k; }
  if(box(l,vec2(L.x,.216),vec2(.0235,.0024))<0.)c=dark*1.6; 
  if(box(l,vec2(L.x,.232),vec2(.0125,.0145))<0.)c=mix(vec3(.95,.72,.38),vec3(1.,.95,.8),flash()+.35);
  if(abs(abs(lx)-.0063)<.0008&&box(l,vec2(L.x,.232),vec2(.0125,.0145))<0.)c=dark;
  if(l.y>.246&&l.y<.262&&abs(lx)<.0165*(1.-(l.y-.246)/.017))c=vec3(.16,.03,.03)*(1.+M);
  if(box(l,vec2(L.x+.075,.147),vec2(.034,.011))<0.){c=mix(vec3(.05,.055,.07),vec3(.28,.17,.16),M); if(box(vec2(mod(l.x-L.x-.045,.02)-.01,l.y),vec2(0.,.147),vec2(.0035,.0042))<0.)c=vec3(1.,.70,.34);}
  float ry=(l.y-.158)/.016; if(ry>0.&&ry<1.&&abs(l.x-L.x-.075)<.038-.022*ry)c=dark*1.3;
  float g=length(l-L); c+=vec3(1.,.80,.48)*(beam(l)*.62*(.75+.5*fbm(l*5.+vec2(T*.08,0.)))*(1.-.45*M)+(.0045+.030*flash())/(g+.012)*.34);
  c+=vec3(.5,.6,.8)*.035*fbm(vec2(p.x*2.-T*.03,q.y*7.))*exp(-abs(q.y)*9.)*2.;
  c=c*(1.+.35*c)/(1.+c*.85); c=pow(max(c,0.),vec3(.80)); vec2 v=gl_FragCoord.xy/R-.5; c*=1.-dot(v,v)*.75; c+=(h(gl_FragCoord.xy+fract(T)*91.)-.5)*.016;
  O=vec4(c,1.);
}`;
export function film(w,h){const cv=document.createElement('canvas');cv.width=w;cv.height=h;const g=cv.getContext('webgl2',{preserveDrawingBuffer:true});
 const sh=(t,s)=>{const x=g.createShader(t);g.shaderSource(x,s);g.compileShader(x);if(!g.getShaderParameter(x,g.COMPILE_STATUS))throw g.getShaderInfoLog(x);return x};
 const p=g.createProgram();g.attachShader(p,sh(g.VERTEX_SHADER,`#version 300 es
 void main(){vec2 a=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(a,0,1);}`));g.attachShader(p,sh(g.FRAGMENT_SHADER,FS));g.linkProgram(p);g.useProgram(p);
 const u=n=>g.getUniformLocation(p,n);return(t,m)=>{g.viewport(0,0,w,h);g.uniform2f(u('R'),w,h);g.uniform1f(u('T'),t);g.uniform1f(u('M'),m);g.drawArrays(g.TRIANGLES,0,3);return cv}}
// Night turns to dawn over the length of the film.
export const mood=ms=>Math.min(1,Math.max(0,(ms-3.2e6)/1.4e6));
export async function put(name,blob){await fetch('/'+name,{method:'PUT',body:blob})}
