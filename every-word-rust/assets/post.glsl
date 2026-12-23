#version 330 core
precision highp float;uniform sampler2D C;uniform vec2 res,sunp;uniform float ex,time,sv,flash;uniform vec3 sunc;out vec4 o;
vec3 bl(vec2 u,float l){vec2 s=exp2(l)/vec2(textureSize(C,0));vec3 c=textureLod(C,u,l).rgb*.25;
 c+=(textureLod(C,u+s*vec2(1,0),l).rgb+textureLod(C,u-s*vec2(1,0),l).rgb+textureLod(C,u+s*vec2(0,1),l).rgb+textureLod(C,u-s*vec2(0,1),l).rgb)*.125;
 c+=(textureLod(C,u+s,l).rgb+textureLod(C,u-s,l).rgb+textureLod(C,u+s*vec2(1,-1),l).rgb+textureLod(C,u-s*vec2(1,-1),l).rgb)*.0625;return c;}
float h(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
void main(){vec2 u=gl_FragCoord.xy/res;vec3 c=textureLod(C,u,0.).rgb;
 vec3 b=bl(u,2.)*.3+bl(u,3.5)*.25+bl(u,5.)*.25+bl(u,6.3)*.2;
 c=mix(c,b,.12)+max(b-.9,0.)*.12;
 if(sv>0.){vec2 d=(sunp-u)/32.;vec3 g=vec3(0);vec2 q=u+d*h(gl_FragCoord.xy+time);float w=1.;for(int i=0;i<30;i++){g+=min(max(textureLod(C,q,3.).rgb-2.2,0.),6.)*w;q+=d;w*=.95;}c+=g*.0135*sv;}
 c*=ex;c+=flash*vec3(.5,.42,.36)*.12;
 vec2 v=u-.5;c*=1.-.55*dot(v,v);
 c=clamp((c*(2.51*c+.03))/(c*(2.43*c+.59)+.14),0.,1.);
 c=pow(c,vec3(1./2.2));c+=(h(gl_FragCoord.xy+fract(time)*91.)-.5)*.016;o=vec4(c,1);}
