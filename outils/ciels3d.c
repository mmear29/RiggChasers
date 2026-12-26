// Dessine les ciels « en volume » du jeu : apocalypse, volcan, cité alien.
// (jour, couchant et nuit viennent de ciels.c ; ici le décor est une grille de
// voxels 3D, pour les îles volantes, les arches, les coulées de lave...)
// Même format que ciels.c : un cube de 6 faces empilées (+X -X +Y -Y +Z -Z),
// l'astre peint à l'azimut 0. La sortie est un BMP, à convertir en PNG.
//
//   cl /O2 /fp:fast /arch:AVX2 /openmp /utf-8 ciels3d.c        (Visual Studio)
//   gcc -O3 -march=native -ffast-math -fopenmp ciels3d.c -o ciels3d -lm
//   ciels3d apo|volcan|alien cube 1280 sortie.bmp                    le ciel
//   ciels3d nom vue 560 210 azimut hauteur champ sortie.bmp      une vignette
//   ciels3d nom pano 1800 330 60 -6 sortie.bmp            tout le tour (essai)
//   ciels3d volcan lave 1280 sortie.bmp      la carte de sa lave (skies/volcan_lave.png) :
//       rouge = matière (255 et 200 coulée, 140 veine, 90 lac), vert = hauteur
//       (une case = 1,6), bleu = lueur autour ; animée par shaders/ciel_lave.wgsl
//   ciels3d apo feux 1280 sortie.bmp         ses incendies (skies/apocalypse_feux.png) :
//       rouge = distance (cases ; 255 : le ciel), vert = fenêtre en feu, bleu =
//       lueur des feux. Écrit aussi la liste des foyers, à recopier dans
//       world/scenery/war_sky.rs ; animée par shaders/ciel_guerre.wgsl
//
// Hauteur de l'astre (`sun_el`) : la même que `elevation` dans world/sky.rs.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { float x, y, z; } V;
static inline V v(float x, float y, float z) { return (V){x, y, z}; }
static inline V add(V a, V b) { return v(a.x + b.x, a.y + b.y, a.z + b.z); }
static inline V mul(V a, float k) { return v(a.x * k, a.y * k, a.z * k); }
static inline float dot(V a, V b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline V norm(V a) { return mul(a, 1.f / sqrtf(dot(a, a))); }
static inline V mix(V a, V b, float t) { return add(mul(a, 1 - t), mul(b, t)); }
static inline float cl(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
static inline float ss(float a, float b, float x) { float t = cl((x - a) / (b - a)); return t * t * (3 - 2 * t); }
static V rgb(int h) { return v(((h >> 16) & 255) / 255.f, ((h >> 8) & 255) / 255.f, (h & 255) / 255.f); }
static inline uint32_t hsh(int x, int y, int z) {
    uint32_t h = (uint32_t)x * 374761393u + (uint32_t)y * 668265263u + (uint32_t)z * 2147483647u + 1013904223u;
    h = (h ^ (h >> 13)) * 1274126177u; h ^= h >> 16; h *= 2654435761u; return h ^ (h >> 15);
}
static inline float rnd(int x, int y, int z) { return (hsh(x, y, z) & 0xffffff) / 16777216.f; }
static float noise(float x, float y, float z) {
    int i = floorf(x), j = floorf(y), k = floorf(z);
    float a = x - i, b = y - j, c = z - k, s = 0;
    a = a * a * (3 - 2 * a); b = b * b * (3 - 2 * b); c = c * c * (3 - 2 * c);
    for (int n = 0; n < 8; n++)
        s += rnd(i + (n & 1), j + ((n >> 1) & 1), k + (n >> 2)) * ((n & 1) ? a : 1 - a) * ((n & 2) ? b : 1 - b) * ((n & 4) ? c : 1 - c);
    return s;
}
static float fbm(float x, float y, float z, int o) {
    float s = 0, a = .5f, t = 0;
    while (o--) { s += a * noise(x, y, z); t += a; a *= .5f; x = x * 2 + 17; y = y * 2 + 5; z = z * 2 + 31; }
    return s / t;
}

#define DEG 0.017453293f
enum { APO, VOLCAN, ALIEN };
static int sky; static V sun; static float sun_el;
#define N 440
#define H 150
#define C 13.f
#define MID (N/2)
static unsigned char *vox, *coule;
#define VX(i,k,j) vox[((size_t)(k)*N+(j))*N+(i)]
static void put(int i,int k,int j,int m){ if(i<0||j<0||k<0||i>=N||j>=N||k>=H) return; float x=i-MID,z=j-MID; if(x*x+z*z>216*216||x*x+z*z<22*22) return; VX(i,k,j)=m; }
static int get(int i,int k,int j){ return i<0||j<0||k<0||i>=N||j>=N||k>=H?0:VX(i,k,j); }
// position (cases) depuis l'azimut (degrés, + = droite de l'astre) et la distance (cases)
static void pol(float az,float r,int*i,int*j){ *i=MID-(int)roundf(sinf(az*DEG)*r); *j=MID+(int)roundf(cosf(az*DEG)*r); }
static int seed=1; static float R(void){ return rnd(seed++,77,13); }
static float RR(float a,float b){ return a+(b-a)*R(); }

enum { M_=0, BETON, BETON2, ROUILLE, GRAVAT, FUMEE, FEU, MOUSSE, BASALTE, LAVE, LAVE2, CROUTE, CERAM, INDIGO, TEAL, CYAN, MAGENTA, OR, ROCHE, NUAGE, VERRE, HERBE };
static int emis(int m){ return m==FEU||m==LAVE||m==LAVE2||m==CYAN||m==MAGENTA||m==OR; }
static V mcol(int m){ switch(m){
 case BETON: return rgb(0x8a7f70); case BETON2: return rgb(0x625a51); case ROUILLE: return rgb(0x66412f); case GRAVAT: return rgb(0x5c4c3b);
 case FUMEE: return rgb(0x39322f); case FEU: return rgb(0xff9a35); case MOUSSE: return rgb(0x57503c);
 case BASALTE: return rgb(0x4b3c42); case LAVE: return rgb(0xffb636); case LAVE2: return rgb(0xff5a1c); case CROUTE: return rgb(0x33262b);
 case CERAM: return rgb(0xc9bdec); case INDIGO: return rgb(0x4b3f92); case TEAL: return rgb(0x3d8fa6); case CYAN: return rgb(0x6ffff0);
 case MAGENTA: return rgb(0xff62d2); case OR: return rgb(0xffe07a); case ROCHE: return rgb(0x6a4f86); case NUAGE: return rgb(0xe6b9e6);
 case VERRE: return rgb(0x7fd8e8); case HERBE: return rgb(0x3fbf9a);} return v(1,0,1); }

// (MSVC /O2 saute des lignes de voxels dans ces boucles)
#pragma optimize("",off)
// ───────── post-apocalyptique ─────────
static void ruine(int ci,int cj,int w,int d,int h,float dmg,float lean,int id){
  int m=id%5==0?ROUILLE:id%2?BETON:BETON2;
  for(int k=0;k<h;k++) for(int b=-d;b<=d;b++) for(int a=-w;a<=w;a++){
    int per=abs(a)==w||abs(b)==d, floor_=k%4==0, x=ci+a+(int)(k*lean), z=cj+b;
    float top=h*(1-dmg*fbm((ci+a)*.23f,id*3.1f,(cj+b)*.23f,3)*1.25f);
    int pot=per&&((abs(a)==w&&abs(b)==d)||(abs(a)==w?(b+d)%3==0:(a+w)%3==0)); float ht=top+dmg*13*rnd(a+id,5,b);
    if(k>top){ if(pot&&k<ht) put(x,k,z,ROUILLE); else if(per&&k%4==0&&k<top+dmg*6) put(x,k,z,ROUILLE); continue; }
    if(!per&&!floor_) continue;
    if(per&&!pot&&!floor_&&fbm(x*.21f+id,k*.19f,z*.21f,3)>.545f) continue;
    put(x,k,z,k<3&&rnd(x,k,z)<.35f?MOUSSE:(floor_&&per?BETON2:m));
  }
}
// Les foyers : un par part de tour, au sommet d'un immeuble qu'on voit bien
#define FEUX 16
static struct { int i,k,j; float az,r; } feu[FEUX]; static int nfeu;
static int sommet(int i,int j){ int k=H-1; while(k>0&&!get(i,k,j)) k--; return k; }
static void foyers(void){
  for(int n=0;n<FEUX;n++){ float best=-1; int bi=0,bj=0,bk=0; float ba=0,br=0;
    for(int t=0;t<260;t++){ float az=-180+(n+.15f+.7f*RR(0,1))*360.f/FEUX, r=RR(70,185); int i,j; if(az>-28&&az<-1) continue; /* la grande roue */ pol(az,r,&i,&j); int k=sommet(i,j); if(k<9||k>52) continue;
      int m=get(i,k,j); if(m!=BETON&&m!=BETON2&&m!=ROUILLE) continue;
      int cache=0; for(float q=36;q<r-6;q+=1){ int a,b; pol(az,q,&a,&b); if(sommet(a,b)*r/q>k+2) cache=1; } if(cache) continue;
      // (haut dans l'image, sans être toujours les mêmes tours)
      float note=k/r*(.6f+.8f*R()); if(note>best){ best=note; bi=i;bj=j;bk=k;ba=az;br=r; } }
    if(best>0){ feu[nfeu].i=bi; feu[nfeu].k=bk; feu[nfeu].j=bj; feu[nfeu].az=ba; feu[nfeu].r=br; nfeu++; } } }
// force des feux reçue en un point (0 à 1), et part de feu de cette fenêtre
static float chauffe(float x,float y,float z,float porte){ float s=0; for(int n=0;n<nfeu;n++){ float a=x-feu[n].i,b=(y-feu[n].k)*.75f,c=z-feu[n].j; s+=expf(-(a*a+b*b+c*c)/(porte*porte)); } return cl(s); }
static void build_apo(void){
  for(int j=0;j<N;j++) for(int i=0;i<N;i++){ float x=i-MID,z=j-MID,r=sqrtf(x*x+z*z); if(r<34) continue;
    int h=(int)((fbm(i*.06f,2,j*.06f,4)-.44f)*17*ss(34,80,r)+ss(150,210,r)*fbm(i*.03f,9,j*.03f,3)*16); for(int k=0;k<h;k++) put(i,k,j,rnd(i,k,j)<.08f?ROUILLE:rnd(i,k,j)<.16f?MOUSSE:GRAVAT); }
  for(int n=0;n<270;n++){ float az=RR(-180,180),r=RR(48,195);
    float dens=powf(.5f+.5f*cosf((az-68)*DEG),4)+powf(.5f+.5f*cosf((az+75)*DEG),4)*.9f+powf(.5f+.5f*cosf((az-175)*DEG),5)*.8f+.14f;
    if(R()>dens) continue; int ci,cj; pol(az,r,&ci,&cj); float a=R(); int h=6+(int)(13*R()*ss(40,80,r)+66*a*a*a*fminf(1,dens)*ss(45,100,r));
    ruine(ci,cj,2+(int)(R()*3.4f),2+(int)(R()*3.4f),h,.35f+.6f*R(),0,n+3); }
  int i,j; pol(27,112,&i,&j); ruine(i,j,4,4,50,.45f,.42f,1003); pol(47,112,&i,&j); ruine(i,j,5,5,44,.6f,0,1001);
  pol(-33,125,&i,&j); ruine(i,j,5,4,58,.55f,0,1002); pol(118,105,&i,&j); ruine(i,j,4,4,40,.5f,-.33f,1005);
  // tours de refroidissement
  for(int t=0;t<3;t++){ pol(-112+t*13,t==1?165:138,&i,&j); for(int k=0;k<34;k++){ float q=k/34.f,rad=13.5f-15*q+11.5f*q*q;
    for(int a=-15;a<=15;a++) for(int b=-15;b<=15;b++){ float d=hypotf(a,b); if(d<rad&&d>rad-1.8f&&k<34-(t!=1)*20*ss(.45f,.75f,noise((i+a)*.13f,t*7+1,(j+b)*.13f))) put(i+a,k,j+b,k>30?ROUILLE:k%9==8?BETON2:BETON); } } }
  // autoroute effondrée, devant l'astre
  for(int x=-150;x<=150;x++){ int gap=(x>-16&&x<9)||(x>62&&x<75)||(x>-98&&x<-90); int zc=MID+66+(int)(7*sinf(x*.022f)); float dr=x>=9&&x<22?(22-x)*.6f:x<=-16&&x>-25?(x+25)*.45f:0;
    if(!gap) for(int b=-3;b<=3;b++){ int y=8-(int)dr; put(MID+x,y,zc+b,BETON2); if(abs(b)==3&&rnd(x,1,b)<.75f) put(MID+x,y+1,zc+b,BETON); }
    if(((x%14)+14)%14==0) for(int k=0;k<(gap?3+(int)(4*rnd(x,3,3)):8);k++) for(int b=-1;b<=1;b++) put(MID+x,k,zc+b,BETON); }
  // grande roue brisée
  { float az=-14; pol(az,84,&i,&j); float tx=cosf(az*DEG),tz=sinf(az*DEG);
    for(int q=0;q<900;q++){ float t=q/900.f*6.2832f; if(t>.55f&&t<1.35f) continue; for(int e=0;e<2;e++) put(i+roundf(tx*cosf(t)*(15-e*3)),18+roundf(sinf(t)*(15-e*3)),j+roundf(tz*cosf(t)*(15-e*3)),ROUILLE); }
    for(int s=0;s<10;s++){ if(s==1||s==2) continue; float t=s*.62832f; for(float u=0;u<15;u+=.5f) put(i+roundf(tx*cosf(t)*u),18+roundf(sinf(t)*u),j+roundf(tz*cosf(t)*u),BETON2);
      for(int k=0;k<2;k++) put(i+roundf(tx*cosf(t)*17),17+roundf(sinf(t)*16)-k,j+roundf(tz*cosf(t)*17),s%2?FEU*0+MOUSSE:ROUILLE); }
    for(int k=0;k<18;k++) for(int s=-1;s<=1;s+=2) put(i+roundf(tx*s*(18-k)*.45f),k,j+roundf(tz*s*(18-k)*.45f),BETON2); }
  foyers();
}
// ───────── volcan ─────────
static const float chute[9][3]={{-24,5.5f,1},{17,3.2f,.8f},{58,7,1},{83,2.5f,.7f},{128,5,1},{171,3.5f,.9f},{-142,7.5f,1},{-98,3,.75f},{-62,4,1}};
static void build_volcan(void){
  for(int j=0;j<N;j++) for(int i=0;i<N;i++){ float x=i-MID,z=j-MID,r=sqrtf(x*x+z*z); if(r<34||r>216) continue;
    float az=atan2f(-x,z)/DEG, ca=x/r,sa=z/r;
    float R0=122+30*(fbm(ca*2.2f+5,1,sa*2.2f+5,3)-.5f)*2+7*(noise(i*.12f,4,j*.12f)-.5f);
    float rim=66+44*(fbm(ca*3+9,7,sa*3+9,4)-.35f)*1.6f; float s=(r-R0);
    float h=s>0?s*1.7f:-1; if(h>0){ float st=9; float f=h/st; h=(floorf(f)+ss(.45f,1,f-floorf(f)))*st+4*(fbm(i*.15f,3,j*.15f,2)-.5f); if(h<1)h=1; }
    if(h>rim) h=rim+3*(noise(i*.3f,1,j*.3f)-.5f);
    if(s<=0){ // lac de lave et croûte
      float n=fbm(i*.07f,5,j*.07f,3); if(r>40) put(i,0,j,n>.56f?CROUTE:n>.5f?LAVE2:LAVE); if(n>.64f) put(i,1,j,CROUTE); if(n>.7f) put(i,2,j,CROUTE); continue; }
    for(int k=0;k<h;k++){ int m=BASALTE; float n=fbm(i*.055f,k*.05f,j*.055f,3); if(fabsf(n-.5f)<.011f&&fbm(i*.03f,k*.03f+9,j*.03f,2)>.5f) m=LAVE2; else if((k/5+(int)(noise(i*.05f,1,j*.05f)*4))%3==0) m=CROUTE;
      for(int c=0;c<9;c++) if(k<rim*chute[c][2]+4){ float d=az-chute[c][0]-3.2f*(noise(k*.07f,c*9,2)-.5f)*2; if(d>180)d-=360; if(d<-180)d+=360; d=fabsf(d)*DEG*r; float w=chute[c][1]*(.62f+.9f*noise(k*.13f,c*5,8)+.9f*(k<7?(7-k)/7.f:0)); if(d<w){ m=d<w*.55f?LAVE:LAVE2; if(k<H) coule[((size_t)k*N+j)*N+i]=1; } }
      put(i,k,j,m); } }
  // aiguilles d'orgues basaltiques
  for(int n=0;n<34;n++){ float az=n<8?-150+n*43+RR(-9,9):RR(-180,180),r=n<8?RR(52,72):RR(75,118); int ci,cj; pol(az,r,&ci,&cj); int nb=3+R()*9; float hh=RR(6,n%4==0?34:20);
    for(int q=0;q<nb;q++){ int a=ci+RR(-5,5),b=cj+RR(-5,5),h=hh*RR(.35f,1),rad=1+(R()<.5f); int hot=R()<.3f; for(int k=0;k<h;k++) for(int s=-rad;s<=rad;s++) for(int t=-rad;t<=rad;t++) if(abs(s)+abs(t)<=rad+(rad>1)) put(a+s,k,b+t,k<1?LAVE2:hot&&(k%7==3)&&rnd(a+s,k,b+t)<.6f?LAVE2:(k%6==0?CROUTE:BASALTE)); } }
  // arche
  { int i,j; float az=-6; pol(az,86,&i,&j); float tx=cosf(az*DEG),tz=sinf(az*DEG); for(int q=0;q<=240;q++){ float t=q/240.f*3.14159f; float w=3.2f+3.5f*fabsf(cosf(t)); for(int a=-6;a<=6;a++) for(int b=-6;b<=6;b++) for(int c=-4;c<=4;c++) if(a*a+b*b+c*c<w*w*(.6f+.7f*noise(q*.1f+a*.3f,b*.3f,c*.3f))) put(i+roundf(tx*cosf(t)*24)+a,roundf(sinf(t)*19)+b,j+roundf(tz*cosf(t)*24)+c,rnd(q/9,b,a)<.05f?LAVE2:BASALTE); } }
}
// ───────── cité alien ─────────
static void cyl(int ci,int k,int cj,float rad,int m){ int q=ceilf(rad); for(int a=-q;a<=q;a++) for(int b=-q;b<=q;b++) if(a*a+b*b<=rad*rad+.4f) put(ci+a,k,cj+b,m); }
static void ringv(int ci,int k,int cj,float rad,float th,int m){ int q=ceilf(rad); for(int a=-q;a<=q;a++) for(int b=-q;b<=q;b++){ float d=hypotf(a,b); if(d<=rad+.2f&&d>rad-th) put(ci+a,k,cj+b,m);} }
static void dome(int ci,int k0,int cj,float rad,int m){ for(int k=0;k<=rad;k++) cyl(ci,k0+k,cj,sqrtf(rad*rad-k*k),m); }
static void tour(int ci,int y,int cj,int h,int type,int e){ int body=R()<.55f?CERAM:R()<.5f?INDIGO:TEAL; float w=1.6f+R()*1.6f+h*.03f; if(h<7) type=2;
  if(type==0){ // fuseau et soucoupe
    for(int k=0;k<h;k++){ float q=(float)k/h; cyl(ci,y+k,cj,w*(1.25f-1.0f*q),k%12==6?e:body); }
    int s=h*.68f; float d=w*2.3f+1.5f; cyl(ci,y+s-1,cj,d*.6f,INDIGO); cyl(ci,y+s,cj,d,body==CERAM?INDIGO:CERAM); ringv(ci,y+s,cj,d,1,e); cyl(ci,y+s+1,cj,d*.75f,CERAM); cyl(ci,y+s+2,cj,d*.4f,VERRE);
    for(int k=0;k<4;k++) put(ci,y+h+k,cj,e); }
  else if(type==1){ // bulbe
    for(int k=0;k<h;k++){ float q=(float)k/h; cyl(ci,y+k,cj,q<.6f?w*.8f:w*(.8f+1.5f*sinf((q-.6f)/.4f*3.1416f)),k%7==3&&q<.6f?e:q>.76f&&q<.82f?e:body); } for(int k=0;k<5;k++) put(ci,y+h+k,cj,k==4?e:CERAM); }
  else if(type==2){ float r=2.5f+R()*3; cyl(ci,y,cj,r+1,INDIGO); ringv(ci,y+1,cj,r+.6f,1,e); dome(ci,y+1,cj,r,R()<.5f?VERRE:CERAM); }
  else { // deux lames et un anneau flottant
    for(int k=0;k<h;k++){ float q=(float)k/h; int o=1+(int)(2.6f*sinf(q*3.1416f)+.5f); for(int s=-1;s<=1;s+=2) for(int b=-1;b<=1;b++) for(int a=0;a<2;a++) if(q<.86f||b==0) put(ci+s*(o+a),y+k,cj+b,a==0&&b==0&&k%3?e:body); }
    ringv(ci,y+(int)(h*.55f),cj,6.5f,1.2f,e); }
}
static void ile(float az,float r,int y,float rad,int nt){ int ci,cj; pol(az,r,&ci,&cj); int q=rad+2;
  for(int a=-q;a<=q;a++) for(int b=-q;b<=q;b++){ float d=hypotf(a,b)+3*(noise((ci+a)*.25f,y,(cj+b)*.25f)-.5f); if(d>rad) continue; float t=1-d/rad; int dep=1+(int)(rad*1.15f*powf(t,.8f)*(.55f+.8f*noise((ci+a)*.3f,3,(cj+b)*.3f)));
    for(int k=0;k<dep;k++) put(ci+a,y-1-k,cj+b,k==0?INDIGO:rnd(ci+a,k,cj+b)<.03f?CYAN:ROCHE); put(ci+a,y,cj+b,t>.12f&&noise((ci+a)*.2f,6,(cj+b)*.2f)>.5f?HERBE:CERAM); }
  ringv(ci,y-1,cj,rad+2.6f,1.3f,CYAN);
  for(int n=0;n<nt;n++){ float t=R()*6.283f,u=n?RR(.3f,.72f)*rad:0; tour(ci+cosf(t)*u,y+1,cj+sinf(t)*u,n?RR(5,rad*.95f+4):rad*1.5f+6,n?(int)(R()*3):(int)(rad)%2?0:3,R()<.6f?CYAN:MAGENTA); }
}
static void build_alien(void){
  // mer de nuages, au loin, sous la cité
  for(int j=0;j<N;j++) for(int i=0;i<N;i++){ float x=i-MID,z=j-MID,r=sqrtf(x*x+z*z); if(r<112) continue; int h=ceilf(((fbm(i*.045f,2,j*.045f,4)-.40f)*24+1)*ss(110,165,r)); for(int k=0;k<h;k++) put(i,k,j,NUAGE); }
  for(int n=0;n<210;n++){ float az=RR(-180,180),r=RR(58,108); float dens=powf(.5f+.5f*cosf((az+48)*DEG),6)+powf(.5f+.5f*cosf((az-118)*DEG),6)+.6f*powf(.5f+.5f*cosf((az+150)*DEG),8)+.07f; if(R()>dens) continue;
    int i,j; pol(az,r,&i,&j); float a=R(); int h=4+8*R()+46*a*a*a*dens*ss(42,85,r); tour(i,0,j,h,R()*4,R()<.55f?CYAN:R()<.7f?MAGENTA:OR); }
  int i,j; pol(-40,98,&i,&j); tour(i,0,j,66,0,CYAN); pol(-57,92,&i,&j); tour(i,0,j,48,3,MAGENTA); pol(113,96,&i,&j); tour(i,0,j,60,1,MAGENTA); pol(-148,90,&i,&j); tour(i,0,j,50,3,CYAN); pol(6,88,&i,&j); tour(i,0,j,26,0,OR);
  // bord de la plateforme
  for(int q=0;q<6000;q++){ pol(q*.06f,109,&i,&j); put(i,0,j,INDIGO); put(i,1,j,(q/150)%4==0?CYAN:INDIGO); }
  ile(18,150,26,17,7); ile(-14,185,50,14,5); ile(78,140,34,20,8); ile(-88,160,44,19,7); ile(152,150,30,21,8); ile(-176,190,62,15,5); ile(-122,190,24,13,4); ile(50,195,20,12,4); ile(40,175,74,9,3);
  // passerelles de lumière et vaisseaux
  for(int n=0;n<26;n++){ float az=RR(-180,180),r=RR(60,150); pol(az,r,&i,&j); int k=RR(12,60); float s=RR(1.6f,3); cyl(i,k,j,s,INDIGO); ringv(i,k,j,s+.8f,1,R()<.5f?OR:MAGENTA); cyl(i,k+1,j,s*.5f,VERRE); }
}
#pragma optimize("",on)
// ───────── lumière diffusée par ce qui brille ─────────
#define L 4
#define LN (N/L)
#define LH (H/L+1)
static V *lg;
#define LG(i,k,j) lg[((k)*LN+(j))*LN+(i)]
static void glow(void){ lg=calloc(LN*LN*LH,sizeof(V)); V*b=calloc(LN*LN*LH,sizeof(V)),*acc=calloc(LN*LN*LH,sizeof(V));
  for(int k=0;k<H;k++) for(int j=0;j<N;j++) for(int i=0;i<N;i++){ int m=VX(i,k,j); if(!emis(m)) continue; if(get(i+1,k,j)&&get(i-1,k,j)&&get(i,k,j+1)&&get(i,k,j-1)&&get(i,k+1,j)) continue; V*p=&LG(i/L,k/L,j/L); *p=add(*p,mul(mcol(m),1.f/16)); }
  int k; for(int it=0;it<7;it++){ for(int ax=0;ax<3;ax++){ 
      #pragma omp parallel for
      for(k=0;k<LH;k++) for(int j=0;j<LN;j++) for(int i=0;i<LN;i++){ V s=v(0,0,0); for(int o=-1;o<=1;o++){ int a=i+(ax==0)*o,c=k+(ax==1)*o,d=j+(ax==2)*o; if(a<0||c<0||d<0||a>=LN||c>=LH||d>=LN) continue; s=add(s,mul(LG(a,c,d),o?.27f:.46f)); } b[(k*LN+j)*LN+i]=s; }
      memcpy(lg,b,sizeof(V)*LN*LN*LH); }
    for(int q=0;q<LN*LN*LH;q++) acc[q]=add(acc[q],mul(lg[q],1.3f)); }
  memcpy(lg,acc,sizeof(V)*LN*LN*LH); free(b); free(acc); }
static V lum(float x,float y,float z){ x=x/L-.5f;y=y/L-.5f;z=z/L-.5f; int i=floorf(x),k=floorf(y),j=floorf(z); V s=v(0,0,0); for(int n=0;n<8;n++){ int a=i+(n&1),c=k+((n>>1)&1),d=j+(n>>2); if(a<0||c<0||d<0||a>=LN||c>=LH||d>=LN) continue; float w=((n&1)?x-i:1-x+i)*((n&2)?y-k:1-y+k)*((n&4)?z-j:1-z+j); s=add(s,mul(LG(a,c,d),w)); } return s; }

// ───────── fond ─────────
static V gradient(V d){ float e=asinf(cl(d.y))/1.5708f, w=.5f+.5f*dot(norm(v(d.x,0,d.z+1e-5f)),v(0,0,1)); V c;
  if(sky==APO){ c=mix(mix(rgb(0xb98d57),rgb(0xf0c777),ss(.3f,1,w)),mix(rgb(0x94714f),rgb(0xc99a56),ss(.3f,1,w)),ss(0,.16f,e)); c=mix(c,rgb(0x75624f),ss(.12f,.42f,e)); return mix(c,rgb(0x474443),ss(.38f,1,e)); }
  if(sky==VOLCAN){ c=mix(rgb(0xff8a3a),rgb(0xd1472a),ss(0,.2f,e)); c=mix(c,rgb(0x8a2a30),ss(.16f,.42f,e)); return mix(c,rgb(0x3a1a2b),ss(.4f,1,e)); }
  c=mix(mix(rgb(0xf08fc0),rgb(0xffc0b0),ss(.3f,1,w)),rgb(0xa765c9),ss(0,.15f,e)); c=mix(c,rgb(0x4a49ad),ss(.12f,.36f,e)); c=mix(c,rgb(0x1f3f86),ss(.32f,.62f,e)); return mix(c,rgb(0x101c50),ss(.55f,1,e)); }
static V dirp(float az,float el){ return v(-sinf(az*DEG)*cosf(el*DEG),sinf(el*DEG),cosf(az*DEG)*cosf(el*DEG)); }
// case (i,j) d'un disque pixelisé face à `p`, en rayons
static int disque(V d,V p,float rad,int cells,float*pi,float*pj){ float c=dot(d,p); if(c<.4f) return 0; V r=norm(v(-p.z,0,p.x)),u=v(p.y*r.z,p.z*r.x-p.x*r.z,-p.y*r.x); if(u.y<0) u=mul(u,-1);
  float s=tanf(rad*DEG)/cells; *pi=(floorf(dot(d,r)/c/s)+.5f)/cells; *pj=(floorf(dot(d,u)/c/s)+.5f)/cells; return 1; }
static float grains(V d,float G,float dens,int s,float*b){ float ax=fabsf(d.x),ay=fabsf(d.y),az=fabsf(d.z),M=fmaxf(ax,fmaxf(ay,az)); int f=ax==M?(d.x>0):ay==M?2+(d.y>0):4+(d.z>0);
  float p=f<2?d.y:d.x,q=f<2?d.z:f>3?d.y:d.z,x=p/M*G,y=q/M*G; int X=floorf(x),Y=floorf(y); if(rnd(X,Y,s+f)>dens) return 0; float ox=.2f+.6f*rnd(X,Y,s+20+f),oy=.2f+.6f*rnd(X,Y,s+40+f); *b=rnd(X,Y,s+60+f); return fabsf(x-X-ox)<.16f&&fabsf(y-Y-oy)<.16f; }
static V planete(V d,V c,V p,float rad,int cells,V a,V b,V o,int ring){ float i,j; if(!disque(d,p,rad,cells,&i,&j)) return c;
  float ri=i*.94f+j*.34f,rj=-i*.34f+j*.94f, e=hypotf(ri,rj/.27f); int in=i*i+j*j<1; int rg=ring&&e>1.32f&&e<2.15f&&!(e>1.72f&&e<1.8f);
  V rc=mix(rgb(0xffd9b8),rgb(0xc58be0),cl((e-1.3f)/.8f));
  if(rg&&!in) c=mix(c,rc,.82f);
  if(in){ float band=fbm(ri*1.2f+3,rj*5.5f+cells,1,3); V s=mix(a,b,ss(.35f,.65f,floorf(band*9)/9)); float l=cl(.62f-i*.55f+j*.45f); s=mix(o,s,.25f+.75f*floorf(l*6)/6); c=mix(c,s,.94f); if(rg&&rj<0) c=mix(c,rc,.9f); }
  return c; }
static V backdrop(V d){ V c=gradient(d); float g=acosf(fminf(1,dot(d,sun)))/DEG,i,j,b;
  if(sky==APO){ c=mix(c,rgb(0xffe6a4),.6f*expf(-g/15)); if(disque(d,sun,6.4f,10,&i,&j)&&i*i+j*j<1.03f) c=mix(rgb(0xffdf98),rgb(0xfff5d2),cl(.5f+j*.6f)); }
  else if(sky==VOLCAN){ c=mix(c,rgb(0xffa04a),.55f*expf(-g/14)); if(disque(d,sun,5.4f,9,&i,&j)&&i*i+j*j<1.03f) c=rgb(0xffd48a); }
  else { for(int k=0;k<2;k++) if(grains(d,k?26:52,k?.10f:.2f,100+300*k,&b)) c=mix(c,b<.4f?rgb(0xa9fff0):rgb(0xffffff),(.35f+.65f*b)*ss(.22f,.6f,d.y));
    float n=fbm(d.x*4+9,d.y*4,d.z*4,4); c=add(c,mul(rgb(0x2fa59a),ss(.5f,.78f,n)*.6f*ss(.15f,.5f,d.y)));
    c=mix(c,rgb(0xfff0dc),.5f*expf(-g/9)); if(disque(d,sun,3.6f,6,&i,&j)&&i*i+j*j<1.03f) c=rgb(0xfffbea);
    c=planete(d,c,dirp(58,25),15,40,rgb(0xf2a08c),rgb(0xb45aa8),rgb(0x4b3a92),1);
    c=planete(d,c,dirp(-78,33),5.2f,13,rgb(0x9ff0d6),rgb(0x4aa7b4),rgb(0x2f4a94),0); c=planete(d,c,dirp(-164,27),9,24,rgb(0x8fb4ff),rgb(0x6a62d8),rgb(0x2b2f80),0); }
  return c; }
// ───────── plafond de nuages ─────────
#define CN 420
#define CH 6
static unsigned char cloud[CH][CN][CN]; static float cbase,ccell;
static void build_clouds(void){ cbase=sky==ALIEN?1000:sky==VOLCAN?620:330; ccell=sky==ALIEN?40:sky==VOLCAN?26:21;
  for(int k=0;k<CH;k++) for(int j=0;j<CN;j++) for(int i=0;i<CN;i++){ float d;
    if(sky==APO) d=fbm(i*.022f,2.2f,j*.05f,2)*.75f+fbm(i*.09f,k*.6f,j*.13f,3)*.5f-.64f-.045f*k;
    else if(sky==VOLCAN) d=fbm(i*.045f,8.2f,j*.045f,2)*.8f+fbm(i*.14f,k*.6f,j*.14f,3)*.5f-.62f-.04f*k;
    else d=fbm(i*.02f,5.2f,j*.075f,2)*.75f+fbm(i*.08f,k*.7f,j*.2f,3)*.45f-.72f-.08f*k; cloud[k][j][i]=d>0; } }
static V clouds(V d,V c){ if(d.y<.03f) return c; float t0=cbase/d.y,x=d.x*t0/ccell+CN/2+.137f,z=d.z*t0/ccell+CN/2+.291f; int i=floorf(x),j=floorf(z),k=0,ax=1,si=d.x>0?1:-1,sj=d.z>0?1:-1;
  float ix=fabsf(1/(d.x+1e-9f)),iy=1/d.y,iz=fabsf(1/(d.z+1e-9f)),tx=(d.x>0?i+1-x:x-i)*ix,ty=iy,tz=(d.z>0?j+1-z:z-j)*iz,t=0;
  while(k<CH&&i>=0&&j>=0&&i<CN&&j<CN){ if(cloud[k][j][i]){ V n=ax==0?v(-si,0,0):ax==1?v(0,-1,0):v(0,0,-sj); int th=0; for(int m=k;m<CH&&cloud[m][j][i];m++) th++; float l=dot(n,sun),dist=t0+t*ccell,to=.5f+.5f*dot(norm(v(d.x,0,d.z)),v(0,0,1)); V col;
      if(sky==APO){ V lit=mix(rgb(0x9d8060),rgb(0xe3b26c),to); col=mix(rgb(0x55493f),lit,cl(ax==1?.55f-.12f*th:.45f+l)); }
      else if(sky==VOLCAN) col=ax==1?mix(rgb(0xc04a2c),rgb(0x4d2430),cl(.12f+.2f*th)):mix(rgb(0x3b1f2a),rgb(0x8a3a34),cl(.3f+l));
      else col=ax==1?mix(rgb(0xc98ae0),rgb(0x7a62c8),.2f*th):mix(rgb(0x7060c4),rgb(0xffc4dc),cl(.35f+l));
      col=add(col,mul(v(1,1,1),(rnd(i,j,k)-.5f)*.035f)); return mix(c,col,expf(-powf(dist/(sky==APO?3600:sky==VOLCAN?5200:7500),2))*ss(.03f,.09f,d.y)*(sky==ALIEN?.72f:sky==APO?.95f*ss(9,24,acosf(fminf(1,dot(d,sun)))/DEG):.95f)); }
    if(tx<ty&&tx<tz){t=tx;tx+=ix;i+=si;ax=0;} else if(ty<tz){t=ty;ty+=iy;k++;ax=1;} else {t=tz;tz+=iz;j+=sj;ax=2;} }
  return c; }
// ───────── les voxels ─────────
static int ombre(int i,int k,int j){ float x=i+.5f,y=k+.5f,z=j+.5f; for(int s=0;s<110;s++){ x+=sun.x*1.0f;y+=sun.y;z+=sun.z; int m=get(x,y,z); if(y>=H) return 0; if(m&&s>0) return 1; } return 0; }
static V monde(V d,V back){ float x=MID+.513f,y=.25f,z=MID+.517f; int i=x,k=0,j=z,ax=0,si=d.x>0?1:-1,sk=d.y>0?1:-1,sj=d.z>0?1:-1;
  float ix=fabsf(1/(d.x+1e-9f)),iy=fabsf(1/(d.y+1e-9f)),iz=fabsf(1/(d.z+1e-9f)),tx=(d.x>0?i+1-x:x-i)*ix,ty=(d.y>0?1-y:y)*iy,tz=(d.z>0?j+1-z:z-j)*iz,t=0;
  while(i>=0&&j>=0&&k>=0&&i<N&&j<N&&k<H){ int m=VX(i,k,j); if(m){ V n=ax==0?v(-si,0,0):ax==1?v(0,-sk,0):v(0,0,-sj); float w=rnd(i,k,j)-.5f,r=t*C; V c=mcol(m),hor=gradient(v(d.x,.02f,d.z));
      float hx=x+d.x*t,hy=y+d.y*t,hz=z+d.z*t; int e=emis(m);
      if(e){ c=mul(c,.92f+.2f*w); if(m==LAVE||m==LAVE2) c=mix(c,m==LAVE?rgb(0xffe58a):rgb(0xff8a2a),ss(.5f,.8f,fbm(i*.5f,k*.16f,j*.5f,2))); }
      else { float l=cl(dot(n,sun)); if(l>0&&ombre(i+(ax==0?-si:0),k+(ax==1?-sk:0),j+(ax==2?-sj:0))) l=0;
        // creux plus sombres
        int a=i+(ax==0?-si:0),b=k+(ax==1?-sk:0),g=j+(ax==2?-sj:0); int o=(get(a,b+1,g)>0)+(get(a,b-1,g)>0)+(ax!=0&&(get(a+1,b,g)>0))+(ax!=0&&(get(a-1,b,g)>0))+(ax!=2&&(get(a,b,g+1)>0))+(ax!=2&&(get(a,b,g-1)>0));
        V amb=sky==APO?rgb(0x9a8873):sky==VOLCAN?rgb(0x8a5058):rgb(0x9a86d8), sc=sky==APO?rgb(0xffd890):sky==VOLCAN?rgb(0xff9a60):rgb(0xffdcc8);
        float up=.8f+.25f*n.y; V li=add(mul(amb,up*(1-.09f*o)),mul(sc,l*(sky==VOLCAN?.5f:.85f)));
        { V g=lum(hx+n.x*2,hy+n.y*2,hz+n.z*2); float mx=fmaxf(g.x,fmaxf(g.y,g.z)),cap=sky==VOLCAN?1.0f:sky==APO?.8f:.4f; li=add(li,mul(g,cap/(mx+(sky==VOLCAN?2.4f:1.2f)))); }
        // fenêtres vides (ruines) ou allumées (cité)
        if(ax!=1){ float u=(ax==0?hz:hx)*2,q=hy*2,fu=u-floorf(u),fq=q-floorf(q); int in=fu>.2f&&fu<.8f&&fq>.2f&&fq<.8f;
          if((m==BETON||m==BETON2)&&k>0&&k%4&&in&&rnd((int)u,(int)q,ax)<.72f) c=mul(c,.45f);
          if((m==CERAM||m==INDIGO||m==TEAL)&&in&&rnd((int)u,(int)q,ax+5)<(m==INDIGO?.3f:.16f)){ c=rnd((int)u,(int)q,9)<.7f?rgb(0xa8fff2):rgb(0xffe3a0); li=v(1,1,1); } }
        if(sky==APO){ // suie des incendies, traînées sombres, poussière claire en bas
          float s=ss(.50f,.72f,fbm(i*.09f,k*.05f,j*.09f,3)); c=mul(c,1-.42f*s-.30f*chauffe(hx,hy-4,hz,13)); c=mix(c,rgb(0x8a6f50),.45f*ss(14,0,k)); }
        c=mul(c,1+w*(m==BASALTE||m==CROUTE||m==GRAVAT?.22f:.10f)); c=v(c.x*li.x,c.y*li.y,c.z*li.z); c=mul(c,sky==ALIEN?1.0f:sky==APO?1.02f:1.15f); }
      float far_=(sky==APO?2100:sky==VOLCAN?4300:3300)*(e?1.5f:1); if(m==NUAGE) far_*=.8f; if(m==FUMEE) far_*=2.6f;
      return mix(hor,c,expf(-powf(r/far_,1.6f))); }
    if(tx<ty&&tx<tz){t=tx;tx+=ix;i+=si;ax=0;} else if(ty<tz){t=ty;ty+=iy;k+=sk;ax=1;} else {t=tz;tz+=iz;j+=sj;ax=2;} }
  return back; }
static V shade(V d){ V sol=sky==APO?rgb(0x7c6547):sky==VOLCAN?rgb(0x3a2a2e):rgb(0x6d62b0); if(d.y<0&&d.y<-.0005f) return sol; V c=clouds(d,backdrop(d)); c=monde(d,c);
  if(sky==VOLCAN){ float b; for(int k=0;k<2;k++) if(grains(d,k?54:34,.10f,700+k*300,&b)) c=mix(c,b<.5f?rgb(0xff7a2a):rgb(0xffcf6a),(.5f+.5f*b)*(1-ss(.25f,.8f,d.y))); }
  return c; }
// ───────── la carte des incendies ─────────
static void feux(V d,unsigned char*c){ float x=MID+.513f,y=.25f,z=MID+.517f; int i=x,k=0,j=z,ax=0,si=d.x>0?1:-1,sk=d.y>0?1:-1,sj=d.z>0?1:-1;
  float ix=fabsf(1/(d.x+1e-9f)),iy=fabsf(1/(d.y+1e-9f)),iz=fabsf(1/(d.z+1e-9f)),tx=(d.x>0?i+1-x:x-i)*ix,ty=(d.y>0?1-y:y)*iy,tz=(d.z>0?j+1-z:z-j)*iz,t=0;
  c[0]=255; c[1]=c[2]=0; if(d.y<-.0005f){ c[0]=0; return; }
  while(i>=0&&j>=0&&k>=0&&i<N&&j<N&&k<H){ int m=VX(i,k,j); if(m){ float hx=x+d.x*t,hy=y+d.y*t,hz=z+d.z*t; c[0]=(unsigned char)fminf(250,t*hypotf(d.x,d.z)); c[2]=(unsigned char)(255*chauffe(hx,hy,hz,15));
      if(ax!=1&&(m==BETON||m==BETON2)&&k>0&&k%4){ float u=(ax==0?hz:hx)*2,q=hy*2,fu=u-floorf(u),fq=q-floorf(q),h=chauffe(hx,hy,hz,11); if(fu>.2f&&fu<.8f&&fq>.2f&&fq<.8f&&rnd((int)u,(int)q,ax+31)<h*1.3f) c[1]=(unsigned char)(90+165*rnd((int)u,(int)q,ax+37)); }
      return; }
    if(tx<ty&&tx<tz){t=tx;tx+=ix;i+=si;ax=0;} else if(ty<tz){t=ty;ty+=iy;k+=sk;ax=1;} else {t=tz;tz+=iz;j+=sj;ax=2;} } }
static V dcube(int f,float p,float q);
static void carte_feux(int W,unsigned char*o){ int y;
  #pragma omp parallel for schedule(dynamic,8)
  for(y=0;y<W*6;y++) for(int x=0;x<W;x++){ int f=y/W; feux(dcube(f,2*(x+.5f)/W-1,2*(y-f*W+.5f)/W-1),o+3*((size_t)y*W+x)); }
  for(int n=0;n<nfeu;n++) printf("    (%.0f.0, %.0f.0, %d.0),\n",feu[n].az,feu[n].r,feu[n].k); }
// ───────── la carte de la lave ─────────
// Première case touchée : 0 rien, sinon la matière ; `up` : hauteur (cases)
static int lave(V d,float*up){ float x=MID+.513f,y=.25f,z=MID+.517f; int i=x,k=0,j=z,si=d.x>0?1:-1,sk=d.y>0?1:-1,sj=d.z>0?1:-1;
  float ix=fabsf(1/(d.x+1e-9f)),iy=fabsf(1/(d.y+1e-9f)),iz=fabsf(1/(d.z+1e-9f)),tx=(d.x>0?i+1-x:x-i)*ix,ty=(d.y>0?1-y:y)*iy,tz=(d.z>0?j+1-z:z-j)*iz,t=0;
  if(d.y<-.0005f) return 0;
  while(i>=0&&j>=0&&k>=0&&i<N&&j<N&&k<H){ int m=VX(i,k,j); if(m){ *up=y+d.y*t; if(m!=LAVE&&m!=LAVE2) return 0; if(k==0) return 90; if(coule[((size_t)k*N+j)*N+i]) return m==LAVE?255:200; return 140; }
    if(tx<ty&&tx<tz){t=tx;tx+=ix;i+=si;} else if(ty<tz){t=ty;ty+=iy;k+=sk;} else {t=tz;tz+=iz;j+=sj;} }
  return 0; }
static V dcube(int f,float p,float q){ V c=f==0?v(1,-q,-p):f==1?v(-1,-q,p):f==2?v(p,1,q):f==3?v(p,-1,-q):f==4?v(p,-q,1):v(-p,-q,-1); c.z=-c.z; return norm(c); }
static void carte(int W,unsigned char*o){ const int G=W/16+1; float*g=calloc((size_t)G*G*6,sizeof(float)); int q;
  // lueur : part de lave dans un cône autour de chaque direction
  #pragma omp parallel for schedule(dynamic,2)
  for(q=0;q<6*G;q++) for(int a=0;a<G;a++){ int f=q/G; V d=dcube(f,2.f*a/(G-1)-1,2.f*(q%G)/(G-1)-1); V r=norm(fabsf(d.y)<.9f?v(-d.z,0,d.x):v(1,0,0)),u=v(d.y*r.z-d.z*r.y,d.z*r.x-d.x*r.z,d.x*r.y-d.y*r.x); float s=0;
    for(int n=0;n<240;n++){ float an=n*2.39996f,ra=.17f*powf((n+.5f)/240,.8f),h; V e=norm(add(d,add(mul(r,cosf(an)*ra),mul(u,sinf(an)*ra)))); int m=lave(e,&h); s+=m>150?1:m?.35f:0; }
    g[(size_t)q*G+a]=s/240; }
  int y;
  #pragma omp parallel for schedule(dynamic,8)
  for(y=0;y<W*6;y++) for(int x=0;x<W;x++){ int f=y/W; float h=0,p=2*(x+.5f)/W-1,k=2*(y-f*W+.5f)/W-1; int m=lave(dcube(f,p,k),&h);
    float gx=(p+1)*.5f*(G-1),gy=(k+1)*.5f*(G-1); int a=gx,b=gy; if(a>G-2)a=G-2; if(b>G-2)b=G-2; gx-=a; gy-=b; float*t=g+((size_t)f*G+b)*G+a;
    float l=(t[0]*(1-gx)+t[1]*gx)*(1-gy)+(t[G]*(1-gx)+t[G+1]*gx)*gy; unsigned char*c=o+3*((size_t)y*W+x); c[0]=m; c[1]=m?(unsigned char)fminf(255,h*1.6f):0; c[2]=(unsigned char)(255*cl(l*1.6f)); }
  free(g); }
static void ecrire(const char*f,unsigned char*o,int W,int Hh){ int st=(W*3+3)&~3; unsigned char h[54]={'B','M'}; *(int*)(h+2)=54+st*Hh;*(int*)(h+10)=54;*(int*)(h+14)=40;*(int*)(h+18)=W;*(int*)(h+22)=-Hh;*(short*)(h+26)=1;*(short*)(h+28)=24; FILE*F=fopen(f,"wb"); fwrite(h,1,54,F); unsigned char*l=calloc(st,1); for(int y=0;y<Hh;y++){ for(int x=0;x<W;x++) for(int c=0;c<3;c++) l[x*3+c]=o[((size_t)y*W+x)*3+2-c]; fwrite(l,1,st,F);} fclose(F); }
int main(int n,char**a){ sky=!strcmp(a[1],"apo")?APO:!strcmp(a[1],"volcan")?VOLCAN:ALIEN; sun_el=sky==APO?17:sky==VOLCAN?44:31; sun=v(0,sinf(sun_el*DEG),cosf(sun_el*DEG));
  vox=calloc((size_t)N*N*H,1); coule=calloc((size_t)N*N*H,1); if(sky==APO)build_apo(); else if(sky==VOLCAN)build_volcan(); else build_alien();
  if(a[2][0]=='l'){ int W=atoi(a[3]); unsigned char*o=malloc((size_t)W*W*18); carte(W,o); ecrire(a[n-1],o,W,W*6); return 0; }
  if(a[2][0]=='f'){ int W=atoi(a[3]); unsigned char*o=malloc((size_t)W*W*18); carte_feux(W,o); ecrire(a[n-1],o,W,W*6); return 0; }
  build_clouds(); glow();
  int mode=a[2][0],W=atoi(a[3]),Hh=mode=='c'?W*6:atoi(a[4]); const int AA=3; float A=n>5?atof(a[5]):0,B=n>6?atof(a[6]):0,F=n>7?atof(a[7]):0; unsigned char*o=malloc((size_t)W*Hh*3); int y;
  V fw=dirp(A,B),ri=v(-cosf(A*DEG),0,-sinf(A*DEG)),up=v(sinf(A*DEG)*sinf(B*DEG),cosf(B*DEG),-cosf(A*DEG)*sinf(B*DEG)); float tf=tanf(F*DEG/2);
  #pragma omp parallel for schedule(dynamic,4)
  for(y=0;y<Hh;y++) for(int x=0;x<W;x++){ V s=v(0,0,0); for(int k=0;k<AA*AA;k++){ float fx=x+(k%AA+.5f)/AA,fy=y+(k/AA+.5f)/AA; V c;
      if(mode=='c'){ int f=y/W; float p=2*fx/W-1,q=2*(fy-f*W)/W-1; c=f==0?v(1,-q,-p):f==1?v(-1,-q,p):f==2?v(p,1,q):f==3?v(p,-1,-q):f==4?v(p,-q,1):v(-p,-q,-1); c.z=-c.z; c=norm(c); }
      else if(mode=='p') c=dirp(360*fx/W-180,A+(B-A)*fy/Hh);
      else { float p=(2*fx/W-1)*tf,q=(1-2*fy/Hh)*tf*Hh/W; c=norm(add(fw,add(mul(ri,p),mul(up,q)))); }
      s=add(s,shade(c)); } s=mul(s,1.f/(AA*AA)); float dt=(rnd(x,y,3)-.5f)/255; unsigned char*p=o+3*((size_t)y*W+x); p[0]=cl(s.x+dt)*255+.5f;p[1]=cl(s.y+dt)*255+.5f;p[2]=cl(s.z+dt)*255+.5f; }
  ecrire(a[n-1],o,W,Hh); return 0; }
