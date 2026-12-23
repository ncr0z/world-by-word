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
uniform samplerCube HA,HB;
uniform vec2 res,shift; uniform float mn,mx,time,alt,fov,pix,texel; uniform vec3 ro,S; uniform mat3 cam; uniform vec4 P[17],M[3],Mc[3]; uniform int hq;
out vec4 o;
#define AMP P[0].w
#define TEMP P[1].w
#define COVER P[2].w
#define LAVA P[3].w
#define ICE P[4].w
#define SUNC P[8].rgb
const float H=.02,TOP=.115,PI=3.14159265;
vec3 BR,EXT;float SEA,EM;
vec4 smp(vec3 d,float l){if(mx<=0.)return textureLod(HA,d,l);vec4 b=textureLod(HB,d,l);return mx>=1.?b:mix(textureLod(HA,d,l),b,mx);}
float lodAt(float t){return max(0.,log2(t*pix/texel));}
vec4 det(vec3 d,float t,int n){float f=370.,a=.00125;vec4 r=vec4(0);mat3 m=mat3(1);
 for(int i=0;i<n;i++){float w=1.-smoothstep(.15,.5,f*t*pix);if(w<=0.)break;vec4 k=nd(m*d*f);r+=w*a*vec4(k.x,k.yzw*m*f);f*=2.35;a*=.4;m=R3*m;}
 return r*P[13].w;}
float rug(float h){return .22+1.1*smoothstep(.03,.4,h);}
float hAt(vec3 d,float t,int n){float h=smp(d,lodAt(t)).x;float r=h*AMP;if(t*pix*370.<.5)r+=det(d,t,n).x*rug(h);return r;}
vec2 sph(vec3 o_,vec3 d,float R){float r=length(o_),b=dot(o_,d),c=(r-R)*(r+R),h=b*b-c;if(h<0.)return vec2(1e9,-1e9);h=sqrt(h);return vec2(-b-h,-b+h);}
vec2 sphC(vec3 d,float R){float b=dot(ro,d),c=(alt+1.-R)*(1.+alt+R),h=b*b-c;if(h<0.)return vec2(1e9,-1e9);h=sqrt(h);return vec2(-b-h,-b+h);}
float ch(float x,float mu){float c=sqrt(1.5707963*x);if(mu>=0.)return c/((c-1.)*mu+1.);float s=sqrt(max(0.,1.-mu*mu));return 2.*c*exp(min(x-x*s,40.))-c/((c-1.)*-mu+1.);}
// a small planet has thin air at the horizon, so low sun gets extra reddening
float low(float mu){return 1.+3.4*exp(-max(mu,0.)*9.);}
vec3 sunAt(float r,float mu){return SUNC*exp(-(EXT*low(mu)+P[7].w/H)*exp(-max(r-1.,0.)/H)*H*min(ch(r/H,mu),1e4));}
float hash(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}

vec3 atmos(vec3 a,vec3 d,float t0,float t1,int n,float j,out vec3 T){
 vec3 R=vec3(0),Mi=vec3(0),X=vec3(0);float od=0.,c=dot(d,S),last=0.,L=t1-t0;
 float mb=P[7].w/H,pw=t0<=0.?2.:1.;
 for(int i=0;i<n;i++){
  float u1=pow(float(i+1)/float(n),pw),dt=(u1-last)*L,t=t0+(last+(u1-last)*j)*L;last=u1;
  vec3 p=a+d*t;float r=length(p),mu=dot(p,S)/r,k=exp(-max(r-1.,0.)/H);
  od+=k*dt*.5;float tl=k*H*min(ch(r/H,mu),1e4);
  vec3 at=exp(-(BR+mb)*od-(EXT*low(mu)+mb)*tl);
  R+=at*k*dt;Mi+=at*k*dt;X+=exp(-(BR+mb)*od)*k*dt*smoothstep(-.22,.35,mu);
  od+=k*dt*.5;
 }
 T=exp(-(BR+mb)*od);
 float g=.78,ph=.0597*(1.+c*c),pm=.119*(1.-g*g)*(1.+c*c)/((2.+g*g)*pow(1.+g*g-2.*g*c,1.5));
 return SUNC*9.4*(R*BR*ph+Mi*mb*pm*.9+X*BR*.022*vec3(.8,.9,1.1));
}
float ringD(float r){float x=(r-P[11].w)/(P[12].w-P[11].w);if(x<0.||x>1.)return 0.;
 float n=.55+.5*nd(vec3(x*9.,3.3,P[11].w*9.)).x+.35*nd(vec3(x*31.,9.1,2.)).x+.2*nd(vec3(x*120.,5.,7.)).x;
 n*=smoothstep(0.,.05,x)*smoothstep(1.,.93,x)*(1.-.92*smoothstep(.03,.012,abs(x-.63)));return clamp(n,0.,1.)*P[10].w;}
vec3 stars(vec3 d){
 vec3 c=vec3(0);
 for(int l=0;l<3;l++){float f=l==0?70.:l==1?150.:260.;vec3 q=d*f,i=floor(q);
  vec3 h=vec3(hash(i.xy+i.z*17.3),hash(i.yz+i.x*31.7),hash(i.zx+i.y*11.9));
  vec3 s=i+.25+.5*h;float x=length(cross(normalize(s),d))*f;float b=pow(hash(i.xz+i.y*7.1+3.),l==0?38.:62.);
  float wd=max(.045,pix*f*.7);
  c+=b*exp(-x*x/(wd*wd))*mix(vec3(1,.72,.5),vec3(.65,.8,1.),h.y)*(l==0?7.:3.5)*min(1.,.0036/(wd*wd)*4.);}
 vec3 q=d*1.7+P[15].xyz*3.;float w=fbm(q*1.3,2+hq);float n=fbm(q+w*1.1,3+hq),m=fbm(q*1.9+9.-w,2+hq);
 float band=exp(-pow(dot(d,normalize(vec3(.4,.8,-.35)))+.25*w,2.)*7.);
 float dust=smoothstep(-.1,.35,m);
 c+=(P[15].rgb*pow(max(n+.42,0.),2.4)*.5+P[16].rgb*pow(max(m+.3,0.),3.)*.55)*(.15+band)*(1.-.65*dust*band);
 return c;
}
vec3 sky(vec3 a,vec3 d){vec3 T;vec2 x=sph(a,d,1.+TOP);return atmos(a,d,0.,max(x.y,.001),5,.5,T);}
float cloud(vec3 d,float t,float ly){float a=time*.0022;vec3 q=vec3(cos(a)*d.x-sin(a)*d.z,d.y,sin(a)*d.x+cos(a)*d.z);
 float b=smp(q,lodAt(t)).z;
 float k=0.,f=42.,w=.5;for(int i=0;i<(hq>1?4:hq+2);i++){float v=1.-smoothstep(.15,.5,f*t*pix);if(v<=0.)break;k+=v*w*nd(q*f+float(i)*5.+vec3(time*.01*float(i))).x;f*=2.4;w*=.52;}
 return smoothstep(0.,.24,b+k*.13-(1.02-COVER*.78)-ly*.13);}
float shadow(vec3 p,float t){float s=1.,x=max(.0008,t*pix*2.);for(int i=0;i<(hq>1?20:hq>0?13:7);i++){vec3 q=p+S*x;float r=length(q),g=r-1.-smp(q/r,lodAt(t)).x*AMP;s=min(s,.5+22.*g/x);if(s<0.||r>1.+AMP)break;x+=max(x*.36,g*.4);}s=clamp(s,0.,1.);return s*s*(3.-2.*s);}
float outer(vec3 p,vec3 d){ // ring shadow
 if(P[10].w<.01)return 1.;float k=dot(S,P[13].xyz),t=-dot(p,P[13].xyz)/(abs(k)<1e-3?1e-3:k);if(t<0.)return 1.;return 1.-.75*ringD(length(p+S*t));}

vec3 land(vec3 p,vec3 rd,float t){
 float r=length(p);vec3 d=p/r;float l=lodAt(t),e=max(texel*1.3,t*pix*1.2);
 vec3 a=normalize(cross(d,abs(d.y)<.9?vec3(0,1,0):vec3(1,0,0))),b=cross(d,a);
 vec4 s=smp(d,l);float h=s.x;
 float gx=smp(normalize(d+a*e),l).x-smp(normalize(d-a*e),l).x,gy=smp(normalize(d+b*e),l).x-smp(normalize(d-b*e),l).x;
 vec3 g=AMP*(gx*a+gy*b)/(2.*e);
 vec4 dt=t*pix*370.<.5?det(d,t,hq>1?5:hq+3):vec4(0);vec3 gd=dt.yzw*rug(h);gd-=d*dot(gd,d);
 vec3 nb=normalize(d-g),n=normalize(d-g-gd);
 float sl=1.-dot(n,d),nz=nd(d*61.).x*.6+nd(d*173.).x*.4,nf=dt.x*600.;
 float m=clamp(s.y+nz*.12,0.,1.);
 vec3 c=mix(P[1].rgb,P[0].rgb,smoothstep(.36,.64,m));
 c*=1.+.22*nz+.12*nf;
 c=mix(c,P[3].rgb,smoothstep(.034,.018,h+nz*.006)*(1.-LAVA));
 c=mix(c,P[3].rgb*.92,smoothstep(.36,.2,m)*.7);
 float strat=.82+.3*nd(vec3(h*70.+nz,d.xz*4.)).x;
 vec3 rk=P[2].rgb*strat*(1.+.25*nf);
 c=mix(c,rk,smoothstep(.13,.3,sl+.05*nz+.16*smoothstep(.2,.5,h)));
 float tp=TEMP-d.y*d.y*.95-max(h,0.)*.95+nz*.05;
 float sn=smoothstep(.03,-.05,tp)*smoothstep(.62,.36,sl);
 c=mix(c,P[4].rgb*(.94+.06*nf),sn);
 float mu=dot(d,S),ndl=max(dot(n,S),0.);
 float sh=mu>-.25?shadow(p+nb*.0004,t):0.;
 vec3 L=sunAt(r,mu)*outer(p,d);
 float sc=1.-.72*cloud(normalize(d+S*.03/max(mu,.25)),t,.3)*smoothstep(-.1,.1,mu);
 float ao=clamp(1.+(h-smp(d,l+4.).x)*5.5,.35,1.2)*(1.-.35*sl);
 float day=smoothstep(-.18,.3,mu);
 vec3 am=(BR*H*1.5+.05)*SUNC*day*.62*(.6+.4*dot(n,d))+vec3(.012,.016,.027);
 vec3 col=c*(L*ndl*sh*sc*3.+am*ao*1.5+L*.16*max(dot(n,-S+d*1.2),0.)*sc);
 col+=sn*.1*L*sh*pow(max(dot(reflect(rd,n),S),0.),12.);
 float nt=smoothstep(.06,-.14,mu);
 if(P[8].w>.01&&t<1e3){float ct=s.w*(1.-sn)*smoothstep(.12,.04,sl);
  float q=pow(max(nd(d*330.).x*.5+.5,0.),7.)*6.+pow(max(1.-abs(nd(d*68.).x)*2.6,0.),9.)*.9+pow(max(nd(d*900.).x,0.),5.)*9.*(1.-smoothstep(.2,.8,900.*t*pix));
  float pt=(1.-smoothstep(.2,.7,2600.*t*pix));q=mix(q,pow(max(nd(d*2600.).x,0.),7.)*70.*smoothstep(-.1,.5,nd(d*210.).x)+.05,pt);
  col+=P[14].rgb*ct*q*nt*P[8].w*1.6*EM;}
 float gl=P[5].w;if(gl>.01){float q=pow(max(1.-abs(nd(d*47.+nz).x)*2.2,0.),6.)+pow(max(nd(d*1900.).x,0.),7.)*45.*smoothstep(-.2,.5,nd(d*160.).x)*(1.-smoothstep(.2,.8,1900.*t*pix));
  col+=P[9].rgb*gl*q*smoothstep(.42,.62,m)*(1.-sn)*smoothstep(.3,.05,h)*(nt+.03)*.8*EM;}
 if(LAVA>.01){float v=pow(max(1.-abs(nd(d*23.+nz*.5).x)*3.,0.),8.)*smoothstep(.16,.0,h);col+=LAVA*vec3(3.2,.62,.06)*(v*1.3+smoothstep(.03,.0,h)*.6)*(.35+.65*EM);}
 return col;
}
vec3 sea(vec3 p,vec3 rd,float t,float j){
 vec3 d=normalize(p);float mu=dot(d,S),dep=max(-smp(d,lodAt(t)).x*AMP-(1.-SEA),0.);
 vec3 gr=vec3(0);float f=520.,a=.055,v=0.;for(int i=0;i<4;i++){float w=1.-smoothstep(.1,.45,f*t*pix);v+=(1.-w)*a*a;if(w>0.)gr+=w*a*nd(d*f+vec3(time*.5,time*.33,-time*.41)*(1.+float(i)*.6)).yzw;f*=2.1;a*=.62;}
 gr-=d*dot(gr,d);vec3 n=normalize(d-gr);
 vec3 L=sunAt(1.,mu)*outer(p,d);float day=smoothstep(-.18,.3,mu);
 float sh=mu>-.15&&t<.6?shadow(p+d*.0003,t):1.;
 float sc=1.-.7*cloud(normalize(d+S*.03/max(mu,.25)),t,.3)*smoothstep(-.1,.1,mu);
 vec3 wc=mix(P[6].rgb,P[5].rgb,1.-exp(-dep*330.));wc=mix(P[3].rgb*.8,wc,1.-exp(-dep*1500.));
 vec3 col=wc*(L*max(mu,0.)*2.*sh*sc+(BR*H*1.5+.05)*SUNC*day*.6);
 float fr=.02+.98*pow(1.-max(dot(n,-rd),0.),5.);fr=min(fr,.75);
 vec3 rf=reflect(rd,n);rf=normalize(rf+d*max(0.,.02-dot(rf,d)));
 vec3 sk=t<2.5?sky(p*1.0002,rf):BR*H*day;
 col=mix(col,sk,fr);
 float m2=.0012+v*1.6,nh=max(dot(n,normalize(S-rd)),0.);
 col+=L*sh*sc*sc*exp((nh*nh-1.)/(nh*nh*m2+1e-6))/(m2*30.)*(.02+.98*pow(1.-max(dot(normalize(S-rd),S),0.),5.))*1.5;
 float foam=smoothstep(.00042,.0,dep+.00016*nd(d*900.+time*.2).x)*(1.-smoothstep(.3,1.,t));col=mix(col,vec3(.9)*(L*max(mu,.05)*2.*sh+day*.2),foam*.6);
 float nt=smoothstep(.06,-.14,mu);
 col+=P[9].rgb*P[5].w*nt*EM*(exp(-dep*900.)*mix(.12+3.*pow(max(nd(d*430.+time*.12+nd(d*1300.-time*.2).yzw*.25).x,0.),2.)+30.*pow(max(nd(d*3100.+time*.3).x,0.),7.),1.1,smoothstep(.02,.4,alt)+(1.-smoothstep(.02,.4,alt))*smoothstep(.15,.6,3100.*t*pix)*.5)+.5*pow(max(nd(d*700.+time*.3).x,0.),3.)*exp(-dep*160.)*(1.-smoothstep(.2,.7,700.*t*pix)));
 float nz=nd(d*37.).x*.5+nd(d*120.).x*.3;
 float ic=smoothstep(.03,-.04,TEMP-d.y*d.y*.95+.1-ICE*.25+nz*.09);
 float ck=smoothstep(.0,.05,abs(nd(d*58.+nz).x))*smoothstep(.0,.07,abs(nd(d*141.).x)+.02);
 col=mix(col,mix(P[6].rgb*.7,P[4].rgb*.95,ck)*(L*max(mu,0.)*2.7*sh*sc+(BR*H*1.6+.05)*day*.7+.006),ic*.96);
 if(LAVA>.01){vec3 q=d*31.+vec3(0,time*.012,0);float w=nd(q*.6).x;q+=w*1.6;float k=1.-abs(nd(q).x)*1.9,k2=1.-abs(nd(q*3.3).x)*2.,k3=1.-abs(nd(q*11.).x)*2.2;
  float e=pow(max(k,0.),5.)*1.5+pow(max(k2,0.),6.)*.7+pow(max(k3,0.),7.)*.35*(1.-smoothstep(.2,.7,341.*t*pix))+exp(-dep*700.)*.7+.05+.12*max(w,0.);
  vec3 lv=vec3(.02,.014,.014)*(1.+L*max(mu,0.)*3.)+vec3(3.4,.55,.045)*e*e*2.*(.3+.7*EM);col=mix(col,lv,LAVA);}
 return col;
}
void main(){
 vec2 uv=(gl_FragCoord.xy*2.-res)/mn-shift;
 vec3 rd=normalize(cam*vec3(uv*fov,1.));
 BR=P[7].rgb/H;EXT=mix(BR,vec3(.11,.27,.62)*dot(BR,vec3(1)),.8);EM=mix(.2,1.,smoothstep(.02,.4,alt));SEA=1.-(1.-P[9].w)*AMP*1.3;
 float j=fract(hash(gl_FragCoord.xy)+time*7.13);
 float tH=1e9;int kind=0;
 vec2 x=sphC(rd,1.+AMP*1.03),sw=sphC(rd,SEA);
 float tS=sw.y>0.&&P[9].w>.02?(sw.x>0.?sw.x:1e9):1e9;
 if(x.y>0.&&x.x<1e8){
  float t=max(x.x,0.),t1=min(x.y,tS),pt=t,cl=0.;bool hit=false;int NS=hq>1?150:hq>0?100:64;
  for(int i=0;i<NS;i++){vec3 p=ro+rd*t;float r=length(p),g=r-1.-hAt(p/r,t,2);if(g<t*pix*.6){hit=true;break;}pt=t;t+=max(g*.55,t*pix*.8);if(t>t1)break;}
  if(t>t1&&t1<1e8&&t1==tS){vec3 p=ro+rd*t1;if(length(p)-1.-hAt(normalize(p),t1,2)<0.){t=t1;hit=true;}}
  if(hit){float a=pt,b=t;for(int i=0;i<5;i++){float m=.5*(a+b);vec3 p=ro+rd*m;float r=length(p);if(r-1.-hAt(p/r,m,2)<m*pix*.3)b=m;else a=m;}tH=b;kind=1;}
 }
 if(tS<tH){tH=tS;kind=2;}
 if(kind==0){vec2 c=sphC(rd,1.-AMP);if(c.x>0.&&c.x<1e8){tH=c.x;kind=1;}}
 vec3 col=vec3(0),T=vec3(1),A=vec3(0),sp=vec3(0);
 if(kind==1)col=land(ro+rd*tH,rd,tH);
 else if(kind==2)col=sea(ro+rd*tH,rd,tH,j);
 vec2 at=sphC(rd,1.+TOP);
 if(at.y>0.&&at.x<1e8)A=atmos(ro,rd,max(at.x,0.),min(at.y,tH),hq>1?16:hq>0?11:7,.35+.3*j,T);
 float lum=dot(A,vec3(.3,.5,.2));
 // rings
 float tR=1e9,rg=0.;vec3 rc=vec3(0);
 if(P[10].w>.01){float dn=dot(rd,P[13].xyz);float t=-dot(ro,P[13].xyz)/(abs(dn)<1e-4?1e-4:dn);
  if(t>0.&&t<tH){vec3 p=ro+rd*t;float k=ringD(length(p));if(k>0.){tR=t;rg=k*.92;float b=dot(p,S);float ps=b>0.?1.:smoothstep(.98,1.04,length(p-S*b));
   float ph=.6+.9*pow(max(dot(rd,S),0.),5.);rc=P[11].rgb*SUNC*(ps*ph*(1.3+.3*nd(vec3(length(p)*40.,1,1)).x)+.012);}}}
 bool rf=tR<1e8&&at.x>0.&&(tR<at.x||at.x>1e8);
 if(kind==0){
  float occ=1.;
  for(int i=0;i<3;i++){if(M[i].w<=0.)continue;vec3 c=M[i].xyz;vec3 oc=ro-c;float b=dot(oc,rd),q=dot(oc,oc)-M[i].w*M[i].w,h=b*b-q;
   float px=length(oc)*pix;if(b<0.){float cl=sqrt(max(dot(oc,oc)-b*b,0.));float cv=smoothstep(M[i].w+px,M[i].w-px,cl);
    if(cv>0.){vec3 n=normalize(oc+rd*(-b-sqrt(max(h,0.))));vec4 k=nd(n*3.+float(i)*9.),k2=nd(n*9.+float(i)*5.),k3=nd(n*27.);
     vec3 nn=normalize(n-.05*(k2.yzw+k3.yzw*.8)*(1.-.0*k.x));float al=.75+.35*k.x+.15*k2.x;
     vec3 mc=Mc[i].rgb*al*(max(dot(nn,S),0.)*1.9+.008)*SUNC;sp=mix(sp,mc,cv);occ*=1.-cv;}}}
  if(occ>0.){vec3 st=stars(rd)*exp(-lum*50.);
   float c=dot(rd,S),an=acos(min(c,1.));st+=SUNC*(smoothstep(.0235,.021,an)*70.+.9*exp(-an*26.)+.14*exp(-an*7.));sp+=st*occ;}
  if(tR<1e8&&!rf)sp=mix(sp,rc,rg);
  col=sp;
 }
 col=col*T+A;
 // aurora curtains
 if(P[6].w>.01){vec3 au=vec3(0);for(int i=0;i<12;i++){float hh=(float(i)+j)/12.,R=1.045+hh*.075;vec2 q=sphC(rd,R);float t=alt+1.>R?q.x:q.y;if(t<0.||t>tH||t>1e8)continue;
   vec3 d=(ro+rd*t)/R;float la=abs(d.y)+.07*nd(d*2.6+time*.02).x;float bd=exp(-pow((la-.72)*7.,2.));if(bd<.02)continue;
   float w=nd(d*5.+vec3(0,time*.05,0)).x;float k=pow(max(1.-abs(nd(vec3(d.xz*7.+w*1.5,time*.04)).x)*2.3,0.),7.)*(.45+.55*nd(vec3(d.xz*70.,time*.25)).x);
   au+=mix(P[10].rgb,P[9].rgb*.6+vec3(.25,.02,.3),hh)*max(k,0.)*bd*exp(-hh*2.2)*smoothstep(.12,-.12,dot(d,S));}
  col+=au*P[6].w*(kind==0?.75:.5);}
 // cloud deck: stacked shells
 if(COVER>.02){float al=0.;vec3 cc=vec3(0);int LN=hq>1?11:hq>0?7:4;float md=0.;
  for(int i=0;i<LN;i++){float ly=(float(alt>.04?LN-1-i:i)+j*.7)/float(LN),R=1.036+ly*.0095;vec2 q=sphC(rd,R);float t=alt+1.>R?q.x:q.y;if(t<=0.||t>tH||t>1e8)continue;
   vec3 p=ro+rd*t,d=p/R;float k=cloud(d,t,ly);if(k<.004)continue;float mu=dot(d,S);
   float dn=k-cloud(normalize(d+S*.0075),t,ly+.25*max(mu,0.));
   float lit=clamp(.62+dn*.75+ly*.3,.12,1.25);
   k=(1.-pow(1.-k,7./float(LN)))*.66;k*=smoothstep(0.,.006,t)*(1.-smoothstep(.5,1.4,alt<.03?t:0.));
   vec3 L=sunAt(R,mu)*outer(p,d);
   vec3 c=P[12].rgb*(L*lit*(1.8*smoothstep(-.12,.25,mu)+.6*pow(max(dot(rd,S),0.),8.)*(1.-k))+(BR*H*1.4+.07)*SUNC*smoothstep(-.2,.3,mu)*.5+.004);
   c+=LAVA*vec3(.5,.07,.01)*(1.-ly)*smoothstep(.2,-.1,mu)*.35;
   float hz=alt>.2?.25*exp(-.04/H):exp(-(alt+.04)*.5/H);vec3 at_=exp(-BR*hz*min(t,1.2));
   c=c*at_+A*(1.-at_);
   cc+=(1.-al)*k*c;al+=(1.-al)*k;if(al>.985)break;}
  col=col*(1.-al)+cc;}
 if(rf)col=mix(col,rc,rg);
 o=vec4(max(min(col,vec3(90.)),0.),1);
 if(any(isnan(o)))o=vec4(0,0,0,1);
}
