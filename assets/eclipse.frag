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
