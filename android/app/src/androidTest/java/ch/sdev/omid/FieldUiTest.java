package ch.sdev.omid;
import android.app.*;
import android.content.*;
import android.webkit.WebView;
import android.os.SystemClock;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import androidx.test.platform.app.InstrumentationRegistry;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.json.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.lang.reflect.Field;
import java.util.concurrent.*;
import static org.junit.Assert.*;
// QA instrumentation only; never bundled in the application.
@RunWith(AndroidJUnit4.class)
public class FieldUiTest {
 @Test public void driveVisibleUi() throws Exception {
  Instrumentation i=InstrumentationRegistry.getInstrumentation();
  Context c=i.getTargetContext();
  Activity activity=i.startActivitySync(new Intent(c,MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
  Field field=MainActivity.class.getDeclaredField("web");field.setAccessible(true);
  WebView w=(WebView)field.get(activity);
  File dir=c.getCacheDir(),command=new File(dir,"field-command.json"),response=new File(dir,"field-response.json");
  long until=SystemClock.elapsedRealtime()+600000;
  try{
   while(SystemClock.elapsedRealtime()<until){
    if(!command.exists()){Thread.sleep(100);continue;}
    JSONObject req=new JSONObject(new String(Files.readAllBytes(command.toPath()),StandardCharsets.UTF_8));command.delete();
    JSONObject out=new JSONObject().put("id",req.getString("id"));
    boolean finish=false;
    try{
     String op=req.getString("op");
     if("eval".equals(op)){
      CountDownLatch latch=new CountDownLatch(1);String[] result={null};
      i.runOnMainSync(()->w.evaluateJavascript(req.optString("js"),v->{result[0]=v;latch.countDown();}));
      if(!latch.await(8,TimeUnit.SECONDS))throw new IOException("WebView evaluation timeout");
      out.put("value",result[0]==null?JSONObject.NULL:new JSONTokener(result[0]).nextValue());
     }else if("geometry".equals(op)){
      int[] p=new int[2];int[] size=new int[2];
      i.runOnMainSync(()->{w.getLocationOnScreen(p);size[0]=w.getWidth();size[1]=w.getHeight();});
      out.put("value",new JSONObject().put("x",p[0]).put("y",p[1]).put("width",size[0]).put("height",size[1]));
     }else if("clipboard".equals(op)){
      String[] value={""};
      i.runOnMainSync(()->{
       ClipboardManager clipboard=(ClipboardManager)c.getSystemService(Context.CLIPBOARD_SERVICE);
       if(req.has("text"))clipboard.setPrimaryClip(ClipData.newPlainText("QA invitation",req.optString("text")));
       else if(clipboard.hasPrimaryClip()&&clipboard.getPrimaryClip()!=null)value[0]=clipboard.getPrimaryClip().getItemAt(0).coerceToText(c).toString();
      });out.put("value",value[0]);
     }else if("finish".equals(op)){finish=true;out.put("value",true);}
     else throw new IOException("unknown operation");
    }catch(Exception e){out.put("error",e.toString());}
    File temp=new File(dir,"field-response.tmp");
    Files.write(temp.toPath(),out.toString().getBytes(StandardCharsets.UTF_8));
    if(!temp.renameTo(response))throw new IOException("response rename");
    if(finish)return;
   }
   fail("host driver deadline");
  }finally{i.runOnMainSync(activity::finish);}
 }
}
