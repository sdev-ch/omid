package ch.sdev.omid;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.Test;
import org.junit.runner.RunWith;
import static org.junit.Assert.*;
@RunWith(AndroidJUnit4.class)
public class RustProofTest {
    @Test public void nativeCoreActuallyExecutes() {
        String proof=NativeBridge.call("proof");
        assertTrue(proof,proof.startsWith("PASS"));
        assertTrue(proof,proof.contains("Finished: true"));
        assertEquals(64,NativeBridge.call("identity").length());
    }
}
