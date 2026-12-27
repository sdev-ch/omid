// Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only
package ch.sdev.omid;
import android.Manifest;
import android.app.Activity;
import android.content.*;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.webkit.*;
import android.widget.*;
import android.view.View;
import java.io.ByteArrayInputStream;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Consumer;

public final class MainActivity extends Activity {
    private static final String HOST="appassets.androidplatform.net";
    private static final String HOME="https://"+HOST+"/index.html";
    private static final String SOURCE="https://github.com/sdev-ch/omid";
    private static final Set<String> ASSETS=Collections.unmodifiableSet(new HashSet<>(Arrays.asList("index.html","style.css","icon.svg","src/app.mjs","src/protocol.mjs","src/identity.mjs","src/locales.mjs","src/capsule.mjs","src/split.mjs","src/signed-challenge.mjs","src/pair-test.mjs","src/portable-identity.mjs","assets/aio.svg","LICENSE","NOTICE","LICENSES/MIT-legacy.txt")));
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    private WebView web;
    private ScrollView nativePane;
    private TextView result, fingerprint, ownCard;
    private EditText address, peerCard, peerFingerprint;
    private final List<Button> nativeButtons=new ArrayList<>();
    private PermissionRequest pending;
    private boolean disposed=false, nativeBusy=false, french=false;

    private String tr(String en,String fr){return french?fr:en;}
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        french=Locale.getDefault().getLanguage().equals("fr");
        LinearLayout root=new LinearLayout(this);root.setOrientation(LinearLayout.VERTICAL);
        root.setOnApplyWindowInsetsListener((view,insets)->{
            view.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());return insets;
        });
        LinearLayout tabs=new LinearLayout(this);
        Button webTab=new Button(this),rustTab=new Button(this);
        webTab.setText("WebRTC");rustTab.setText("ØMP Rust");
        tabs.addView(webTab,new LinearLayout.LayoutParams(0,-2,1));tabs.addView(rustTab,new LinearLayout.LayoutParams(0,-2,1));root.addView(tabs);
        web=new WebView(this);configureWeb();
        root.addView(web,new LinearLayout.LayoutParams(-1,0,1));
        nativePane=buildNative();
        root.addView(nativePane,new LinearLayout.LayoutParams(-1,0,1));nativePane.setVisibility(View.GONE);
        webTab.setOnClickListener(v->{cancelNativeField();nativePane.setVisibility(View.GONE);web.setVisibility(View.VISIBLE);});
        rustTab.setOnClickListener(v->{if(pending!=null){pending.deny();pending=null;}web.evaluateJavascript("window.dispatchEvent(new Event('omid-background'))",null);web.setVisibility(View.GONE);nativePane.setVisibility(View.VISIBLE);});
        setContentView(root);web.loadUrl(HOME);
    }
    private static boolean local(Uri u){
        return "https".equals(u.getScheme())&&HOST.equals(u.getHost())&&u.getPort()==-1&&u.getUserInfo()==null;
    }
    private static boolean trustedOrigin(Uri u){return local(u)&&(u.getPath()==null||u.getPath().isEmpty()||"/".equals(u.getPath()));}
    private WebResourceResponse blocked(){return new WebResourceResponse("text/plain","UTF-8",403,"Blocked",Collections.emptyMap(),new ByteArrayInputStream(new byte[0]));}
    private void configureWeb(){
        WebSettings s=web.getSettings();s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);s.setAllowContentAccess(false);s.setAllowFileAccessFromFileURLs(false);s.setAllowUniversalAccessFromFileURLs(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setJavaScriptCanOpenWindowsAutomatically(false);s.setSupportMultipleWindows(false);
        s.setMediaPlaybackRequiresUserGesture(false);
        CookieManager.getInstance().setAcceptCookie(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(web,false);
        WebView.setWebContentsDebuggingEnabled(false);
        web.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView v,WebResourceRequest r){
                if(r.isForMainFrame()&&r.hasGesture()&&(SOURCE.equals(r.getUrl().toString())||"https://io.sdev.ch/".equals(r.getUrl().toString())||"https://io.sdev.ch".equals(r.getUrl().toString())||"https://sdev.ch/".equals(r.getUrl().toString())||"https://sdev.ch".equals(r.getUrl().toString()))){
                    try{startActivity(new Intent(Intent.ACTION_VIEW,r.getUrl()));}catch(ActivityNotFoundException ignored){}
                }
                return !HOME.equals(r.getUrl().toString());
            }
            @Override public WebResourceResponse shouldInterceptRequest(WebView v,WebResourceRequest r){
                Uri u=r.getUrl();
                if(!local(u)||!"GET".equals(r.getMethod())||u.getQuery()!=null||u.getFragment()!=null)return blocked();
                String path=u.getPath();if(path==null||path.isEmpty())return blocked();String key=path.substring(1);
                if(!ASSETS.contains(key))return blocked();
                String mime=key.endsWith(".mjs")?"text/javascript":key.endsWith(".css")?"text/css":key.endsWith(".svg")?"image/svg+xml":key.endsWith(".html")?"text/html":"text/plain";
                try{return new WebResourceResponse(mime,"UTF-8",getAssets().open(key));}catch(Exception e){return blocked();}
            }
            @Override public void onReceivedSslError(WebView v,SslErrorHandler h,android.net.http.SslError e){h.cancel();}
        });
        web.setWebChromeClient(new WebChromeClient(){
            @Override public void onPermissionRequest(PermissionRequest request){runOnUiThread(()->ask(request));}
            @Override public void onPermissionRequestCanceled(PermissionRequest request){runOnUiThread(()->{if(pending==request)pending=null;});}
        });
    }
    private void ask(PermissionRequest r){
        if(disposed||pending!=null||!trustedOrigin(r.getOrigin())||web.getVisibility()!=View.VISIBLE){r.deny();return;}
        ArrayList<String> needed=new ArrayList<>();
        for(String resource:r.getResources()){
            String permission;
            if(PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(resource))permission=Manifest.permission.RECORD_AUDIO;
            else if(PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(resource))permission=Manifest.permission.CAMERA;
            else{r.deny();return;}
            if(checkSelfPermission(permission)!=PackageManager.PERMISSION_GRANTED&&!needed.contains(permission))needed.add(permission);
        }
        if(needed.isEmpty())r.grant(r.getResources());else{pending=r;requestPermissions(needed.toArray(new String[0]),42);}
    }
    @Override public void onRequestPermissionsResult(int code,String[] permissions,int[] grants){
        super.onRequestPermissionsResult(code,permissions,grants);
        if(code!=42||pending==null)return;
        PermissionRequest r=pending;pending=null;boolean ok=!disposed&&web.getVisibility()==View.VISIBLE&&grants.length>0;
        for(String resource:r.getResources()){
            String permission=PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(resource)?Manifest.permission.RECORD_AUDIO:Manifest.permission.CAMERA;
            ok&=checkSelfPermission(permission)==PackageManager.PERMISSION_GRANTED;
        }
        if(ok)r.grant(r.getResources());else r.deny();
    }
    private TextView label(LinearLayout l,String value){TextView t=new TextView(this);t.setText(value);t.setTextIsSelectable(true);t.setPadding(0,8,0,8);l.addView(t);return t;}
    private EditText field(LinearLayout l,String hint,int max,boolean multi){
        EditText t=new EditText(this);t.setHint(hint);t.setSingleLine(!multi);t.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(max)});if(multi)t.setMinLines(3);l.addView(t);return t;
    }
    private void action(LinearLayout l,String title,Runnable task){
        Button b=new Button(this);b.setText(title);b.setOnClickListener(v->task.run());l.addView(b);nativeButtons.add(b);
    }
    private ScrollView buildNative(){
        ScrollView scroll=new ScrollView(this);LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);l.setPadding(20,12,20,24);scroll.addView(l);
        label(l,"Ømid · ØMP Rust · 0.1.0");
        label(l,tr("Field-test mode. One reachable peer; keep both devices online. Temporary identity separate from WebRTC. No relay.","Mode test terrain. Un contact joignable ; garder les deux appareils en ligne. Identité temporaire distincte de WebRTC. Aucun relais."));
        action(l,tr("Run local Rust proof","Exécuter la preuve Rust locale"),()->runNative("proof",result::setText));
        action(l,tr("Show my Rust fingerprint","Afficher mon empreinte Rust"),()->runNative("identity",fingerprint::setText));
        fingerprint=label(l,"—");
        action(l,tr("Copy fingerprint","Copier l’empreinte"),()->copy(fingerprint.getText().toString()));
        address=field(l,tr("My Wi-Fi IP:port (e.g. 192.168.1.12:9042)","Mon IP Wi-Fi:port (ex. 192.168.1.12:9042)"),128,false);
        action(l,tr("Create my public card","Créer ma carte publique"),()->runNative("card\n"+address.getText().toString().trim(),ownCard::setText));
        ownCard=label(l,"—");
        action(l,tr("Copy my card privately","Copier ma carte en privé"),()->copy(ownCard.getText().toString()));
        peerCard=field(l,tr("Paste peer card","Coller la carte du contact"),16384,true);
        peerFingerprint=field(l,tr("Full fingerprint verified independently","Empreinte complète vérifiée indépendamment"),64,false);
        action(l,tr("Listen (90 seconds)","Écouter (90 secondes)"),()->fieldTest(true));
        action(l,tr("Connect and test","Connecter et tester"),()->fieldTest(false));
        result=label(l,tr("No test executed yet.","Aucun test exécuté."));
        action(l,tr("Copy test result","Copier le résultat du test"),()->copy(result.getText().toString()));
        ImageView mark=new ImageView(this);mark.setImageResource(ch.sdev.omid.R.drawable.aio_mark);mark.setColorFilter(0xFF91ACFF);mark.setOnClickListener(v->{try{startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse("https://io.sdev.ch")));}catch(ActivityNotFoundException ignored){}});mark.setContentDescription("AIO — Human engineering · AI augmented · Open source");LinearLayout.LayoutParams markParams=new LinearLayout.LayoutParams((int)(38*getResources().getDisplayMetrics().density),(int)(25*getResources().getDisplayMetrics().density));l.addView(mark,markParams);label(l,"© 2026 SDEV · AGPL-3.0-only");
        return scroll;
    }
    private void copy(String s){if(!"—".equals(s))((ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE)).setPrimaryClip(ClipData.newPlainText("Ømid",s));}
    private void fieldTest(boolean listen){
        String fp=peerFingerprint.getText().toString().trim();String card=peerCard.getText().toString();
        if(fp.length()!=64||card.isEmpty()){result.setText(tr("Verify the peer fingerprint and paste its card first.","Vérifiez l’empreinte du contact et collez sa carte."));return;}
        String endpoint=listen?address.getText().toString().trim():"";
        try{String ticket=NativeBridge.call("epoch");runNative((listen?"listen":"connect")+"\n"+ticket+"\n"+endpoint+"\n"+fp+"\n"+card,result::setText);}catch(RuntimeException|LinkageError e){result.setText("ERROR: native operation unavailable");}
    }
    private void runNative(String command,Consumer<String> consumer){
        if(nativeBusy||disposed)return;nativeBusy=true;for(Button b:nativeButtons)b.setEnabled(false);
        result.setText(tr("Rust operation in progress…","Opération Rust en cours…"));
        worker.execute(()->{
            String output;
            try{output=NativeBridge.call(command);}catch(RuntimeException|LinkageError e){output="ERROR: "+e.getClass().getSimpleName();}
            final String done=output;
            runOnUiThread(()->{if(disposed)return;nativeBusy=false;for(Button b:nativeButtons)b.setEnabled(true);if(done.startsWith("ERROR"))result.setText(done);else{consumer.accept(done);if(!command.equals("proof")&&!command.startsWith("listen")&&!command.startsWith("connect"))result.setText(tr("Ready.","Prêt."));}});
        });
    }
    private void cancelNativeField(){try{NativeBridge.call("cancel");}catch(RuntimeException|LinkageError ignored){}}
    @Override protected void onStop(){
        cancelNativeField();
        if(pending!=null){pending.deny();pending=null;}
        if(web!=null)web.evaluateJavascript("window.dispatchEvent(new Event('omid-background'))",null);
        super.onStop();
    }
    @Override protected void onDestroy(){
        cancelNativeField();disposed=true;if(pending!=null){pending.deny();pending=null;}
        worker.shutdownNow();if(web!=null){web.stopLoading();web.destroy();web=null;}
        super.onDestroy();
    }
}
