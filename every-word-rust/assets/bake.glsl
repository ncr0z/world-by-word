#version 330 core
precision highp float; precision highp int; precision highp sampler3D; precision highp samplerCube;
uniform sampler3D N;
vec4 nd(vec3 x){
 vec3 i=floor(x),f=x-i,u=f*f*f*(f*(f*6.-15.)+10.),du=30.*f*f*(f*(f-2.)+1.);
 ivec3 c=ivec3(i)&63;
 vec4 a=texelFetch(N,c,0),b=texelFetch(N,ivec3(c.xy,(c.z+1)&63),0),m=mix(a,b,u.z),e=b-a;
 vec2 n=mix(m.xz,m.yw,u.x),k=mix(e.xz,e.yw,u.x);
 return vec4(2.*mix(n.x,n.y,u.y)-1.,2.*du*vec3(mix(m.y-m.x,m.w-m.z,u.y),n.y-n.x,mix(k.x,k.y,u.y)));
}
const mat3 R3=mat3(0.,.8,.6,-.8,.36,-.48,-.6,-.48,.64);
float fbm(vec3 p,int o){float a=.5,s=0.;for(int i=0;i<o;i++){s+=a*nd(p).x;p=R3*p*2.03+3.1;a*=.5;}return s;}
uniform int face; uniform float size; uniform vec4 B[4];
uniform int mode; uniform samplerCube HA,HB; uniform float mx;
out vec4 o;
uvec3 pcg(uvec3 v){v=v*1664525u+1013904223u;v.x+=v.y*v.z;v.y+=v.z*v.x;v.z+=v.x*v.y;v^=v>>16u;v.x+=v.y*v.z;v.y+=v.z*v.x;v.z+=v.x*v.y;return v;}
vec3 h3(vec3 p){return vec3(pcg(uvec3(ivec3(p)+4096))&65535u)/65535.;}
float ridge(vec3 p,int oc){float a=.5,s=0.,w=1.;for(int i=0;i<oc;i++){float n=1.-abs(nd(p).x*1.5);n=max(n,0.);n*=n;s+=a*n*w;w=clamp(n*1.7,0.,1.);p=R3*p*2.07+7.7;a*=.5;}return s;}
float ero(vec3 p){float a=0.,b=.6;vec3 d=vec3(0);mat3 m=mat3(1);for(int i=0;i<8;i++){vec4 n=nd(p);d+=n.yzw*m*.8;a+=b*n.x/(1.+dot(d,d));b*=.5;p=R3*p*2.;m=R3*m;}return a;}
float crater(vec3 d,float f,vec3 s){
 vec3 q=d*f+s,c=floor(q);float r=0.;
 for(int x=-1;x<2;x++)for(int y=-1;y<2;y++)for(int z=-1;z<2;z++){
  vec3 g=c+vec3(x,y,z),h=h3(g),k=normalize(g+h-s);
  float R=(.18+.5*h.x*h.y)/f,e=length(d-k)/R*step(abs(length(g+h-s)-f),.62);
  if(length(g+h-s)<.01||abs(length(g+h-s)-f)>.62)continue;
  float bowl=min(e*e*1.1-1.,.0)+.35*exp(-pow((e-1.)*4.2,2.));
  r+=bowl*R*f*step(e,2.);
 }return r;}
void main(){
 vec2 p=gl_FragCoord.xy/size*2.-1.;vec3 d;
 if(face==0)d=vec3(1,-p.y,-p.x);else if(face==1)d=vec3(-1,-p.y,p.x);else if(face==2)d=vec3(p.x,1,p.y);
 else if(face==3)d=vec3(p.x,-1,-p.y);else if(face==4)d=vec3(p.x,-p.y,1);else d=vec3(-p.x,-p.y,-1);
 d=normalize(d);
 if(mode==1){o=mix(textureLod(HA,d,0.),textureLod(HB,d,0.),mx);return;}
 vec3 s=B[0].xyz,q=d*B[0].w+s;
 vec3 w=vec3(fbm(q+11.3,5),fbm(q+47.1,5),fbm(q+83.7,5));
 float c=fbm(q*.9+w*B[2].y,8)*2.1+B[1].x;
 float mk=smoothstep(-.12,.42,c+.35*fbm(q*1.9+5.,3));
 float rd=ridge(q*2.3+w*.5,8),er=ero(q*3.1+w*.3);
 float h=c>0.?.02+.2*c+.07*c*max(er,0.):.42*c/(1.+.35*abs(c));
 h+=mk*B[1].y*(rd*rd*1.25+.26*er*rd);
 h+=.035*er*(.35+mk);
 if(B[1].w>0.){float k=h*11.+.7*fbm(q*4.,3),f=fract(k);float t=(floor(k)+smoothstep(.35,.95,f))/11.;h=mix(h,mix(h,t,.86),B[1].w*smoothstep(.02,.1,h));}
 if(B[2].x>0.){float a=dot(q,vec3(9.,3.,14.))+w.x*16.+fbm(q*3.,3)*5.;float u=.5+.5*sin(a*2.);h+=B[2].x*.035*pow(u,1.6)*smoothstep(.02,.1,h)*smoothstep(.45,.15,h);}
 if(B[1].z>0.){h+=B[1].z*(.75*crater(d,2.2,s)+.6*crater(d,5.,s+9.)+.32*crater(d,12.,s+21.)+.16*crater(d,27.,s+33.));}
 float m=clamp(.5+fbm(q*1.6+31.,6)*1.1+B[2].z-.25*max(h,0.),0.,1.);
 vec3 e=d;
 for(int i=0;i<7;i++){vec3 k=normalize(h3(vec3(i,int(B[2].w),3))*2.-1.+1e-3);k=normalize(k*vec3(1,.75,1));float x=length(e-k),a=B[3].y*(2.2+3.*fract(float(i)*.618))*exp(-x*x*(16.+9.*float(i)))*sign(k.y+.001);
  e=e*cos(a)+cross(k,e)*sin(a)+k*dot(k,e)*(1.-cos(a));}
 vec3 cq=e*vec3(1.,1.7,1.)*B[3].x+B[2].w;
 vec3 cw=vec3(fbm(cq+3.,4),fbm(cq+19.,4),fbm(cq+37.,4));
 float cl=.5+.95*fbm(cq+cw*1.3,8);
 float ct=smoothstep(.0,.35,fbm(q*2.7+71.,4)+.12)*smoothstep(.2,.05,h)*smoothstep(.0,.02,h);
 o=vec4(clamp(h,-1.,1.),m,cl,ct);
}
