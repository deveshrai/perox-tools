package dev.perox.peroxide;

import android.content.Context;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import java.net.InetAddress;
import java.net.NetworkInterface;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Devices on the network with Wireless debugging on, found the way adb finds them: adbd
 * advertises _adb-tls-connect._tcp while it's on, and _adb-tls-pairing._tcp while its
 * "Pair device with pairing code" dialog is open. PeroxIDE's own device shows up too
 * (marked as such), which is how it installs on itself.
 *
 * Each entry of list(): "kind|name|host|port|self", kind being "connect" or "pairing".
 */
public final class Nsd {
    private Nsd() {}

    private static final String CONNECT = "_adb-tls-connect._tcp";
    private static final String PAIRING = "_adb-tls-pairing._tcp";
    private static final Map<String, String> FOUND =
            Collections.synchronizedMap(new LinkedHashMap<String, String>());
    private static final ArrayDeque<NsdServiceInfo> TO_RESOLVE = new ArrayDeque<>();
    private static NsdManager manager;
    private static boolean resolving;
    private static final ArrayList<NsdManager.DiscoveryListener> LISTENING = new ArrayList<>();

    /** Starts looking (again); harmless when it already is. */
    public static synchronized void start(Context context) {
        if (manager != null) {
            return;
        }
        manager = (NsdManager) context.getApplicationContext().getSystemService(Context.NSD_SERVICE);
        for (final String type : new String[] {CONNECT, PAIRING}) {
            NsdManager.DiscoveryListener l = new NsdManager.DiscoveryListener() {
                @Override public void onDiscoveryStarted(String t) {}
                @Override public void onDiscoveryStopped(String t) {}
                @Override public void onStartDiscoveryFailed(String t, int code) {}
                @Override public void onStopDiscoveryFailed(String t, int code) {}

                @Override
                public void onServiceFound(NsdServiceInfo info) {
                    resolve(info);
                }

                @Override
                public void onServiceLost(NsdServiceInfo info) {
                    FOUND.remove(kind(info.getServiceType()) + "|" + info.getServiceName());
                }
            };
            LISTENING.add(l);
            manager.discoverServices(type, NsdManager.PROTOCOL_DNS_SD, l);
        }
    }

    /** Stops looking and forgets what was found. */
    public static synchronized void stop() {
        if (manager == null) {
            return;
        }
        for (NsdManager.DiscoveryListener l : LISTENING) {
            try {
                manager.stopServiceDiscovery(l);
            } catch (RuntimeException ignored) {
                // Already stopped.
            }
        }
        LISTENING.clear();
        FOUND.clear();
        manager = null;
    }

    public static String[] list() {
        synchronized (FOUND) {
            return FOUND.values().toArray(new String[0]);
        }
    }

    private static String kind(String type) {
        return type != null && type.contains("pairing") ? "pairing" : "connect";
    }

    // Before Android 14 the manager resolves one service at a time.
    private static synchronized void resolve(NsdServiceInfo info) {
        TO_RESOLVE.add(info);
        next();
    }

    private static synchronized void next() {
        if (resolving || manager == null || TO_RESOLVE.isEmpty()) {
            return;
        }
        resolving = true;
        manager.resolveService(TO_RESOLVE.poll(), new NsdManager.ResolveListener() {
            @Override
            public void onResolveFailed(NsdServiceInfo info, int code) {
                done();
            }

            @Override
            public void onServiceResolved(NsdServiceInfo info) {
                InetAddress host = info.getHost();
                if (host != null) {
                    String address = host.getHostAddress();
                    String kind = kind(info.getServiceType());
                    FOUND.put(kind + "|" + info.getServiceName(),
                            kind + "|" + info.getServiceName() + "|" + address + "|"
                                    + info.getPort() + "|" + (isMine(host) ? "self" : ""));
                }
                done();
            }
        });
    }

    private static synchronized void done() {
        resolving = false;
        next();
    }

    private static boolean isMine(InetAddress address) {
        if (address.isLoopbackAddress()) {
            return true;
        }
        try {
            return NetworkInterface.getByInetAddress(address) != null;
        } catch (Exception e) {
            return false;
        }
    }
}
