// Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only
package ch.sdev.omid;
import java.nio.charset.StandardCharsets;
final class NativeBridge {
    static { System.loadLibrary("omid_android"); }
    private static native byte[] callNative(byte[] command);
    static String call(String command) {
        byte[] input=command.getBytes(StandardCharsets.UTF_8);
        if(input.length==0||input.length>32768) throw new IllegalArgumentException("Input length");
        byte[] output=callNative(input);
        if(output==null) throw new IllegalStateException("Rust bridge failure");
        return new String(output,StandardCharsets.UTF_8);
    }
}
