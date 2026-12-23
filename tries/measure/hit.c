/* Measures one hit of a sound that an agent added: hit <after.wav> <before.wav> <from, seconds> <to, seconds>
   It takes the song before away from the song after, so what's left is only what was added. That's true only if the agent
   changed nothing else and Master's limiter did nothing: "left outside" says how much there is before <from>. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
typedef struct{long n;double rate;double*x;}Wav; /* both sides, one after the other in time */
static Wav load(char*p){FILE*f=fopen(p,"rb");unsigned char h[12];Wav w={0};int fmt=0,bits=0;
  if(!f||fread(h,1,12,f)!=12){fprintf(stderr,"can't read %s\n",p);exit(2);}
  for(;;){unsigned char c[8];if(fread(c,1,8,f)!=8){fprintf(stderr,"no sound in %s\n",p);exit(2);}
    unsigned n=c[4]|c[5]<<8|c[6]<<16|(unsigned)c[7]<<24;
    if(!memcmp(c,"fmt ",4)){unsigned char b[64]={0};if(n>64||fread(b,1,n,f)!=n)exit(2);
      fmt=b[0]|b[1]<<8;bits=b[14]|b[15]<<8;w.rate=b[4]|b[5]<<8|b[6]<<16|b[7]<<24;
      if((b[2]|b[3]<<8)!=2){fprintf(stderr,"%s isn't stereo\n",p);exit(2);}
      if(fmt==0xfffe)fmt=b[24];}
    else if(!memcmp(c,"data",4)){unsigned char*d=malloc(n);n=fread(d,1,n,f);int B=bits/8;w.n=n/(2*B);w.x=malloc(w.n*2*sizeof(double));
      for(long i=0;i<2*w.n;i++){unsigned char*x=d+i*B;double v;
        if(fmt==3&&B==4){float t;memcpy(&t,x,4);v=t;}
        else if(B==3)v=(int)((unsigned)x[0]<<8|(unsigned)x[1]<<16|(unsigned)x[2]<<24)/2147483648.0;
        else if(B==2)v=(short)(x[0]|x[1]<<8)/32768.0;
        else{fprintf(stderr,"%d bits: not known\n",bits);exit(2);}
        w.x[i]=v;}
      free(d);fclose(f);return w;}
    else fseek(f,n+(n&1),SEEK_CUR);}}
static double db(double v){return 20*log10(v+1e-12);}
int main(int c,char**v){
  if(c!=5){fprintf(stderr,"hit <after.wav> <before.wav> <from> <to>\n");return 2;}
  Wav a=load(v[1]),b=load(v[2]);double R=a.rate;if(b.rate!=R){fprintf(stderr,"different rates\n");return 2;}
  long i0=atof(v[3])*R,i1=atof(v[4])*R;if(i1>a.n)i1=a.n;if(i0<0||i0>=i1){fprintf(stderr,"nothing there\n");return 2;}
  long n=i1-i0;double*l=malloc(n*sizeof(double)),*r=malloc(n*sizeof(double));double out=0;
  for(long i=0;i<i0;i++)for(int s=0;s<2;s++)out=fmax(out,fabs(a.x[2*i+s]-(i<b.n?b.x[2*i+s]:0)));
  double top=0;
  for(long i=0;i<n;i++){long t=i0+i;l[i]=a.x[2*t]-(t<b.n?b.x[2*t]:0);r[i]=a.x[2*t+1]-(t<b.n?b.x[2*t+1]:0);top=fmax(top,fmax(fabs(l[i]),fabs(r[i])));}
  printf("left outside, before it: %.0f dB. Loudest of the hit: %.1f dB\n",db(out),db(top));
  if(top<1e-4){puts("There's no hit here.");return 1;}
  /* The last sample that's this loud. In a file of 24 bits the smallest step is -138 dB, and less than that counts as silent. */
  long first=0;while(fmax(fabs(l[first]),fabs(r[first]))<top*.001)first++;
  double lim[]={-20,-40,-60};printf("it starts at %.3f s and rings until it's",(i0+first)/R);
  for(int k=0;k<3;k++){long last=0;double x=top*pow(10,lim[k]/20);for(long i=0;i<n;i++)if(fabs(l[i])>x||fabs(r[i])>x)last=i;printf("%s %g dB down: %.0f ms",k?",":"",-lim[k],(last-first)*1000/R);}
  long last=0;for(long i=0;i<n;i++)if(fabs(l[i])>3e-7||fabs(r[i])>3e-7)last=i;
  printf(". Silent after %.0f ms%s\n",(last-first)*1000/R,last>n-R/100?" OR MORE: it's still sounding at the end of what was measured":"");
  /* Where its sound is, by a Fourier transform of all of it. */
  long N=1;while(N<n*2)N*=2;double*re=calloc(N,sizeof(double)),*im=calloc(N,sizeof(double));
  for(long i=0;i<n;i++){re[i]=l[i];im[i]=r[i];} /* |X(f)|^2+|X(-f)|^2 is both sides' power together */
  for(long i=1,j=0;i<N;i++){long m=N>>1;for(;j&m;m>>=1)j^=m;j^=m;if(i<j){double t=re[i];re[i]=re[j];re[j]=t;t=im[i];im[i]=im[j];im[j]=t;}}
  for(long m=2;m<=N;m*=2){double w=-2*M_PI/m;for(long k=0;k<m/2;k++){double cr=cos(w*k),ci=sin(w*k);for(long i=k;i<N;i+=m){long j=i+m/2;double x=re[j]*cr-im[j]*ci,y=re[j]*ci+im[j]*cr;re[j]=re[i]-x;im[j]=im[i]-y;re[i]+=x;im[i]+=y;}}}
  double all=0,lo[4]={0},E[]={60,100,200,1000},best=0,at=0;
  for(long k=1;k<N/2;k++){double p=re[k]*re[k]+im[k]*im[k]+re[N-k]*re[N-k]+im[N-k]*im[N-k],hz=k*R/N;all+=p;for(int e=0;e<4;e++)if(hz<E[e])lo[e]+=p;if(p>best)best=p,at=hz;}
  printf("of its sound, below 60 Hz: %.0f %%, below 100: %.0f %%, below 200: %.0f %%, below 1000: %.0f %%. Strongest at %.1f Hz\n",100*lo[0]/all,100*lo[1]/all,100*lo[2]/all,100*lo[3]/all,at);
  return 0;}
