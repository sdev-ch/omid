package ch.sdev.omid;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.Test;
import org.junit.runner.RunWith;
import static org.junit.Assert.*;
@RunWith(AndroidJUnit4.class)
public class RustProofTest {
    @Test public void nativeLocaleSelectionIsIsolated() {
        assertEquals("Français",MainActivity.choose("fr","English","Français","العربية"));
        assertEquals("العربية",MainActivity.choose("ar","English","Français","العربية"));
        assertEquals("English",MainActivity.choose("en","English","Français","العربية"));
    }
    @Test public void nativeCoreActuallyExecutes() {
        String proof=NativeBridge.call("proof");
        assertTrue(proof,proof.startsWith("PASS"));
        assertTrue(proof,proof.contains("Finished: true"));
        assertEquals(64,NativeBridge.call("identity").length());
        String card=NativeBridge.call("card\n127.0.0.1:9042");
        assertTrue(card.startsWith("OMID-CONTACT-2\n"));
        String epoch=NativeBridge.call("epoch");NativeBridge.call("cancel");assertNotEquals(epoch,NativeBridge.call("epoch"));
    }
}
