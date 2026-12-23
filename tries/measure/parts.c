#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#define R 48000.0
typedef struct{double b0,b1,b2,a1,a2,x1,x2,y1,y2;}Q;
static double q(Q*f,double x){double y=f->b0*x+f->b1*f->x1+f->b2*f->x2-f->a1*f->y1-f->a2*f->y2;f->x2=f->x1;f->x1=x;f->y2=f->y1;f->y1=y;return y;}
static Q pass(int hi,double hz,double Qf){double w=2*M_PI*hz/R,c=cos(w),a=sin(w)/2/Qf,n=1+a;Q f={0};double k=hi?(1+c)/2:(1-c)/2;f.b0=k/n;f.b1=(hi?-2*k:2*k)/n;f.b2=k/n;f.a1=-2*c/n;f.a2=(1-a)/n;return f;}
static long N;static double*L[2];
static void load(char*p){FILE*f=fopen(p,"rb");unsigned char h[12];fread(h,1,12,f);int fmt=0,bits=0;for(;;){unsigned char c[8];if(fread(c,1,8,f)!=8)exit(1);unsigned n=c[4]|c[5]<<8|c[6]<<16|(unsigned)c[7]<<24;if(!memcmp(c,"fmt ",4)){unsigned char b[64];fread(b,1,n,f);fmt=b[0]|b[1]<<8;bits=b[14]|b[15]<<8;if(fmt==0xfffe)fmt=b[24];}else if(!memcmp(c,"data",4)){unsigned char*d=malloc(n);n=fread(d,1,n,f);int B=bits/8;N=n/(2*B);for(int s=0;s<2;s++){L[s]=malloc(N*8);for(long i=0;i<N;i++){unsigned char*x=d+(2*i+s)*B;double v;if(fmt==3){float t;memcpy(&t,x,4);v=t;}else if(B==3)v=((int)(x[0]<<8|x[1]<<16|(unsigned)x[2]<<24))/2147483648.0;else v=(short)(x[0]|x[1]<<8)/32768.0;L[s][i]=v;}}printf("%s: format %d, %d bits, %.2f s\n",p,fmt,bits,N/R);return;}else fseek(f,n,SEEK_CUR);}}
static double*band(int s,double lo,double hi){double*o=malloc(N*8);Q a=pass(1,lo?lo:20,.541),b=pass(1,lo?lo:20,1.307),c=pass(0,hi,.541),d=pass(0,hi,1.307);for(long i=0;i<N;i++){double x=L[s][i];if(lo)x=q(&b,q(&a,x));if(hi<23000)x=q(&d,q(&c,x));o[i]=x;}return o;}
static double pw(double*a,long i,long j){double e=0;if(j>N)j=N;for(long k=i;k<j;k++)e+=a[k]*a[k];return j>i?e/(j-i):0;}
static double db(double p){return 10*log10(p+1e-20);}
static double*K[2];
static double lufs(long i,long j){/* gated, BS.1770 */double bl[20000];int n=0;for(long k=i;k+19200<=j&&k+19200<=N;k+=4800)bl[n++]=pw(K[0],k,k+19200)+pw(K[1],k,k+19200);double s=0;int m=0;for(int k=0;k<n;k++)if(db(bl[k])-.691>-70)s+=bl[k],m++;double g=db(s/m)-.691-10;s=0;m=0;for(int k=0;k<n;k++)if(db(bl[k])-.691>g)s+=bl[k],m++;return db(s/m)-.691;}
int main(int c,char**v){load(v[1]);int new=v[1][0]=='n';double bar=240/126.*R;
for(int s=0;s<2;s++){Q a={1.53512485958697,-2.69169618940638,1.19839281085285,-1.69065929318241,.73248077421585},b={1,-2,1,-1.99004745483398,.99007225036621};K[s]=malloc(N*8);for(long i=0;i<N;i++)K[s][i]=q(&b,q(&a,L[s][i]));}
double E[]={0,60,120,250,1000,4000,8000,24000};double*B[7][2];for(int k=0;k<7;k++)for(int s=0;s<2;s++)B[k][s]=band(s,E[k],E[k+1]);
printf("whole: %.2f LUFS\n",lufs(0,N));
int sn[]={1,3,9,17,33,37,41,57,59,61,65},so[]={1,3,5,9,13,17};int*S=new?sn:so,ns=new?10:5;
printf("%-7s %6s %6s |%7s%7s%7s%7s%7s%7s%7s | side-mid  L/R corr, L-R dB\n","bars","peak","LUFS","<60","-120","-250","-1k","-4k","-8k",">8k");
for(int k=0;k<ns;k++){long i=(S[k]-1)*bar,j=(S[k+1]-1)*bar;if(j>N)j=N;double pk=0,lr=0,m=0,d=0;for(long t=i;t<j;t++){double l=L[0][t],r=L[1][t];pk=fmax(pk,fmax(fabs(l),fabs(r)));lr+=l*r;m+=(l+r)*(l+r);d+=(l-r)*(l-r);}
printf("%2d-%-4d %6.1f %6.1f |",S[k],S[k+1]-1,20*log10(pk),lufs(i,j));for(int b=0;b<7;b++)printf("%7.1f",db(pw(B[b][0],i,j)+pw(B[b][1],i,j))-3);printf(" | %6.1f %6.2f %6.1f\n",db(d/m),lr/sqrt(pw(L[0],i,j)*pw(L[1],i,j))/(j-i),db(pw(L[0],i,j)/pw(L[1],i,j)));}
printf("LUFS every bar:");for(int b=0;b<(new?65:17);b++)printf("%s%.1f",b%8?" ":"\n  ",db(pw(K[0],b*bar,(b+1)*bar)+pw(K[1],b*bar,(b+1)*bar))-.691);puts("");
/* the first kick by itself: beats 1.0-1.5 */
printf("kick tones, 60-220 ms:");double hz[]={47,94,141,188,235};for(int k=0;k<5;k++){double a=0,b=0,w=0;for(long t=.06*R;t<.22*R;t++){double z=sin(M_PI*(t-.06*R)/(.16*R));z*=z;a+=z*L[0][t]*cos(2*M_PI*hz[k]*t/R);b+=z*L[0][t]*sin(2*M_PI*hz[k]*t/R);w+=z;}printf(" %g Hz %.1f",hz[k],20*log10(2*hypot(a,b)/w));}puts("");
double beat=bar/4;int db0=2; /* bar 3 */
printf("open hat above 8k, dB each 20 ms from its start (bars 3-8, average):");for(int k=0;k<13;k++){double e=0;for(int b=2;b<(new?8:4);b++){long t=b*bar+beat*.5+k*960;e+=pw(B[6][0],t,t+960)+pw(B[6][1],t,t+960);}printf(" %.0f",db(e/(new?6:2)));}puts("");
printf("clap 1-4k, dB each 2 ms from beat 2 of bar 3:");for(int k=0;k<40;k++){long t=2*bar+beat+k*96;printf(" %.0f",db(pw(B[4][0],t,t+96)+pw(B[4][1],t,t+96)));}puts("");
printf("bass 60-250 on bar 2, dB each sixteenth:");for(int k=0;k<16;k++){long t=bar+k*beat/4;printf(" %.0f",db(pw(B[1][0],t,t+beat/4)+pw(B[2][0],t,t+beat/4)));}puts("");
printf("chord+echo 250-4k, bars %s, dB each eighth from beat 1:",new?"33-36":"");if(new)for(int k=0;k<32;k++){long t=32*bar+k*beat/2;printf("%s%.0f",k%8?" ":" | ",db(pw(B[3][0],t,t+beat/2)+pw(B[4][0],t,t+beat/2)));}puts("");return 0;}
