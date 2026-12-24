// {"nombre":"Eclipse","producto":"Moonly Presence","estado":"propuesto","titular":"Hazte ver","scale":0.8,"base":"#07040f","acc":"#7b45f5","tint":"#ff5fa8","lit":"#ffcfd6"}
// Hacerse visible: la luna negra eres tú (uFocus la coloca y le da tamaño). Desconectado solo se adivina el borde; al conectar (uMood) estalla la corona.
vec3 estrellas(vec2 p,float corte,float t){
  vec2 i=floor(p),f=fract(p)-.5;float h=hash(i);
  vec2 c=.62*(vec2(hash(i+3.1),hash(i+7.7))-.5);float d=length(f-c);
  float on=step(corte,h),tw=.78+.22*sin(t*(.5+h*1.4)+h*40.);
  return mix(uAcc+.25,uLit,hash(i+5.))*on*tw*(exp(-d*d*900.)+.10*exp(-d*22.));
}
// Hilos de la corona: ruido estirado hacia fuera que fluye alejándose del disco.
float hilos(vec2 e,float lr,float t){
  vec2 w=e+.13*vec2(noise(e*3.+lr*1.3-t*.10),noise(e*3.+9.-lr+t*.08));
  float a=noise(w*5.5+vec2(lr*.9-t*.16,t*.04)),b=noise(w*13.+vec2(t*.05,lr*1.6-t*.26)),c=noise(w*31.+vec2(lr*2.1-t*.34,3.));
  return .50*a+.32*b+.18*c;
}
// Roca: borde mordido por el ruido, cráteres y luz solo por el lado de la corona. Devuelve color y tapado.
vec4 roca(vec2 d,float tam,vec2 luz,float h,float t){
  vec2 p=rot(h*6.3+t*(h-.5)*.55)*d/tam;float r=length(p);
  if(r>1.3)return vec4(0.);
  vec2 e=p/max(r,1e-3);
  float borde=.70+.34*noise(e*1.5+h*31.)+.10*(noise(e*4.5+h*17.)-.5);
  float px=1.6/(uRes.y*tam),tapa=smoothstep(borde+px,borde-px,r);
  float q=clamp(r/borde,0.,1.),z=sqrt(max(1.-q*q,0.));
  vec2 b=p*3.+h*23.;float n0=fbm(b),e1=.16;
  vec2 rel=vec2(fbm(b+vec2(e1,0.))-n0,fbm(b+vec2(0.,e1))-n0)*4.6;
  float ci=length(fract(p*1.5+h*9.)-.5);rel+=normalize(fract(p*1.5+h*9.)-.5+1e-3)*.55*exp(-pow((ci-.26)*13.,2.));
  vec3 n=normalize(vec3(e*q-rel,z*.85+.12));
  vec2 lu=rot(h*6.3+t*(h-.5)*.55)*luz;
  float da=max(dot(n,normalize(vec3(lu,.18))),0.);
  vec3 c=vec3(.040,.026,.062)*(.6+.8*n0)+mix(uTint,uLit,.52)*da*(.30+.55*n0)*mix(.22,.86,uMood);
  c+=mix(uTint,uLit,.3)*pow(q,6.)*max(dot(e,lu),0.)*.55*mix(.2,1.,uMood);
  return vec4(c,tapa);
}
// Estrella fugaz: cabeza clara y estela que se afina. Cada carril tira la suya a su ritmo.
vec3 fugaz(vec2 o,float cx,float k,float t){
  float cada=3.3+k*1.3,T=t/cada+k*.39,n=floor(T),p=fract(T)*cada/1.45;
  if(p>1.)return vec3(0.);
  float h=hash(vec2(n,k+1.)),h2=hash(vec2(k+5.,n)),grande=step(.72,h2);
  vec2 dir=normalize(vec2(-1.,-.55-.60*h2)),ini=vec2(cx+mix(.02,.62,h),.55);
  vec2 d=o-ini-dir*p*(1.05+.35*h2);
  float a=-dot(d,dir),l=dot(d,vec2(-dir.y,dir.x)),largo=mix(.30,.62,grande);
  float u=clamp(a/largo,0.,1.),an=mix(.0026,.0044,grande)*(1.-.75*u);
  float cola=step(0.,a)*(1.-u)*(1.-u)*(exp(-l*l/(an*an))+.16*exp(-abs(l)*mix(150.,90.,grande)));
  float cab=exp(-dot(d,d)*mix(30000.,13000.,grande))+.22*exp(-length(d)*mix(95.,60.,grande));
  float vida=smoothstep(0.,.12,p)*smoothstep(1.,.62,p);
  return (mix(uLit,uTint,smoothstep(.05,.75,u))*cola*1.25+uLit*cab*1.35)*vida;
}
vec3 wall(vec2 uv,vec2 m,float s,float t){
  vec2 o=uv-vec2(0.,s*.12);
  vec2 c=uFocus.xy-m*.25;float R=uFocus.z;
  vec2 d=o-c;float r=length(d),q=r/R;vec2 e=d/max(r,1e-4);
  // Galaxia: polvo morado en una banda inclinada, con grietas negras.
  vec2 g=rot(-.55)*(o-m*.1);
  vec2 w=vec2(fbm(g*2.1+vec2(t*.012,0.)),fbm(g*2.1+vec2(4.2,-t*.010)));
  float polvo=fbm(g*vec2(1.7,2.9)+w*1.7+vec2(t*.016,0.));
  float banda=exp(-pow(abs(g.y+.10*sin(g.x*2.2)+.04),2.)*7.);
  float nube=smoothstep(.40,.80,polvo)*(.50+.95*banda);
  vec3 col=uBase+vec3(.10,.030,.24)*nube*2.1+uTint*.30*nube*smoothstep(.50,.78,w.x)+uAcc*.20*nube*smoothstep(.52,.80,w.y);
  col*=.70+.45*uMood;
  vec2 se=o+vec2(t*.0022,0.);
  float cielo=(1.-.7*smoothstep(.55,.75,polvo)*banda);
  col+=estrellas(se*26.-m*8.,.86,t)*.80*cielo+estrellas(rot(.7)*se*52.-m*14.,.90,t+9.)*.50*cielo;
  // Cinturón de asteroides y estrellas fugaces: siempre por detrás de la luna.
  for(int i=0;i<3;i++)col+=fugaz(o,c.x,float(i),t)*mix(.45,1.,uMood);
  // Corona.
  float fuera=smoothstep(.985,1.015,q),x=max(q-1.,0.),lr=log(max(q,1.));
  float vivo=mix(.16,1.,uMood);
  float giro=t*.035;vec2 er=rot(giro)*e;
  float h=hilos(er,lr*2.2,t);
  // Alas largas a los lados y penachos cortos en los polos, como en un eclipse real.
  float ala=.55+.75*pow(abs(er.x),1.6)+.35*noise(er*2.1+t*.05);
  float cor=exp(-x*mix(3.4,1.75,uMood)/ala);
  float hilo=smoothstep(.30,.80,h);
  float cuerpo=cor*(.30+1.05*hilo*hilo);
  // Onda de presencia: cada pocos segundos un anillo de luz se aleja y enciende los hilos.
  float a=fract(t/9.)*4.2,oy=x-a*.55;
  float onda=exp(-oy*oy*(oy>0.?60.:9.))*exp(-a*.75)*smoothstep(0.,.25,a)*uMood;
  cuerpo+=onda*(.10+.75*hilo);
  vec3 tono=mix(uLit,uTint,smoothstep(.0,.30,x));tono=mix(tono,uAcc,smoothstep(.22,1.05,x));tono=mix(tono,vec3(.16,.22,.85),smoothstep(1.0,2.4,x));
  col*=1.-.55*exp(-x*1.4)*vivo*fuera;
  col+=tono*cuerpo*vivo*fuera;
  // Los asteroides giran en un anillo inclinado y la corona los ilumina desde dentro.
  for(int i=0;i<11;i++){
    float n=float(i),h1=hash(vec2(n,2.)),h2=hash(vec2(n,9.));
    float an=n*.571+h1*.35+t*(.042+.022*h2),lej=1.27+.62*h2;
    vec2 pr=rot(.32)*vec2(cos(an)*lej*1.12,sin(an)*lej*.96);
    pr+=.03*vec2(sin(t*.21+n),cos(t*.17+n*2.));
    float tam=(.060+.24*h1*h1*h1+.05*step(.6,h2))*(1.-.22*sin(an))*R;
    vec2 dd=o-c-pr*R-m*(.3+.5*h1);
    if(dot(dd,dd)<tam*tam*1.7){vec4 ro=roca(dd,tam,-normalize(pr),h1,t);col=mix(col,ro.rgb,ro.a);}
  }
  // Polvo de piedra menuda que las acompaña.
  vec2 pa=rot(-.32)*(o-c)/R;float la2=length(pa/vec2(1.12,.96)),an2=atan(pa.y/.96,pa.x/1.12)-t*.034;
  vec2 ce=vec2(an2*14.324,la2*7.),ic=floor(ce),fc=fract(ce)-.5;ic.x=mod(ic.x,90.);float hc=hash(ic+3.);
  vec2 oc=.5*(vec2(hash(ic+1.7),hash(ic+8.2))-.5);float dc=length((fc-oc)*vec2(la2*.5,1.));
  col+=mix(uTint,uLit,.45)*step(.72,hc)*exp(-dc*dc*mix(420.,130.,hash(ic+6.)))*exp(-pow((la2-1.62)*2.6,2.))*.55*mix(.25,1.,uMood)*fuera;
  // Borde encendido y llamaradas pegadas al disco.
  float llama=smoothstep(.52,.86,noise(er*4.3+vec2(t*.05,2.)))*(.5+.5*noise(er*19.+t*.2));
  float borde=exp(-x*mix(46.,13.,llama*uMood));
  col+=mix(uTint,uLit,.45)*borde*fuera*mix(.20,.62+.55*llama,uMood);
  // Disco: luna en sombra, con mares apenas visibles por la luz que vuelve.
  vec2 lp=d/R;float mar=fbm(lp*2.3+7.);
  vec3 luna=vec3(.030,.016,.062)+vec3(.030,.018,.060)*smoothstep(.40,.65,mar);
  luna+=uAcc*.20*smoothstep(.72,1.,q)*(.35+.65*uMood)*(.6+.4*dot(e,vec2(.6,.8)));
  col=mix(luna,col,fuera);
  // Anillo de diamante: la primera cuenta de luz que recorre el borde.
  float ang=.80+.45*sin(t*.09);vec2 dp=d-R*vec2(cos(ang),sin(ang));
  float dl=length(dp)/R,dia=smoothstep(.25,1.,uMood)*(.80+.20*sin(t*.7));
  vec2 dr=rot(.5)*dp/R;
  float cruz=exp(-abs(dr.x)*3.4)*exp(-abs(dr.y)*70.)+exp(-abs(dr.y)*4.2)*exp(-abs(dr.x)*80.);
  col+=dia*mix(.30,1.,fuera)*(uLit*(1.5*exp(-dl*dl*90.)+.85*cruz)+mix(uTint,uLit,.4)*.62*exp(-dl*4.2));
  return col/(1.+.72*dot(col,vec3(.3,.5,.2)));
}
