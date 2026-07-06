package com.ta.attendant.mobile;

import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;

/**
 * Capacitor bridge to Rust {@code ta-mobile-bridge} FFI (Wave C6 / Gate 5).
 * Loads {@code libta_mobile_bridge.so} when present; falls back to mock responses for CP-08 smoke.
 */
@CapacitorPlugin(name = "TaMobile")
public class TaMobilePlugin extends Plugin {

    private static boolean nativeLoaded = false;

    static {
        try {
            System.loadLibrary("ta_mobile_bridge");
            nativeLoaded = true;
        } catch (UnsatisfiedLinkError e) {
            nativeLoaded = false;
        }
    }

    private static native int taMobileInit();
    private static native String taMobileTextQuery(String text);
    private static native String taMobileRedButton(double lat, double lng);

    private boolean ensureNative() {
        if (!nativeLoaded) {
            return false;
        }
        return taMobileInit() == 0;
    }

    @PluginMethod
    public void textQuery(PluginCall call) {
        String text = call.getString("text", "");
        if (nativeLoaded && ensureNative()) {
            try {
                String reply = taMobileTextQuery(text);
                JSObject ret = new JSObject();
                ret.put("text", reply);
                call.resolve(ret);
                return;
            } catch (UnsatisfiedLinkError ignored) {
                // fall through to mock
            }
        }
        JSObject ret = new JSObject();
        ret.put(
            "text",
            "(Spark) I heard you say: \"" + text + "\". Running locally with mock inference."
        );
        call.resolve(ret);
    }

    @PluginMethod
    public void redButton(PluginCall call) {
        Double lat = call.getDouble("lat");
        Double lng = call.getDouble("lng");
        if (nativeLoaded && ensureNative() && lat != null && lng != null) {
            try {
                String reply = taMobileRedButton(lat, lng);
                JSObject ret = new JSObject();
                ret.put("text", reply);
                ret.put("meshMock", false);
                call.resolve(ret);
                return;
            } catch (UnsatisfiedLinkError ignored) {
                // fall through to mock
            }
        }
        String loc = "";
        if (lat != null && lng != null) {
            loc = String.format(" Location: %.4f, %.4f.", lat, lng);
        }
        JSObject ret = new JSObject();
        ret.put(
            "text",
            "🚨 RED BUTTON ACTIVATED by Explorer:" + loc + " Emergency alert sent to all family members."
        );
        ret.put("meshMock", true);
        call.resolve(ret);
    }
}
