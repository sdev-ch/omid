/* Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only */
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <stddef.h>
extern int32_t omid_android_call(const uint8_t*,size_t,uint8_t*,size_t);
JNIEXPORT jbyteArray JNICALL Java_ch_sdev_omid_NativeBridge_callNative(JNIEnv *env,jclass cls,jbyteArray command) {
    (void)cls;
    if (!command) return NULL;
    jsize n=(*env)->GetArrayLength(env,command);
    if(n<=0||n>32768) return NULL;
    uint8_t *input=malloc((size_t)n), *out=malloc(32768);
    jbyteArray result=NULL;
    if(!input||!out) goto done;
    (*env)->GetByteArrayRegion(env,command,0,n,(jbyte*)input);
    if((*env)->ExceptionCheck(env)) goto done;
    int32_t count=omid_android_call(input,(size_t)n,out,32768);
    if(count<0||count>32768) goto done;
    result=(*env)->NewByteArray(env,count);
    if(result) (*env)->SetByteArrayRegion(env,result,0,count,(jbyte*)out);
done:
    free(input);free(out);return result;
}
