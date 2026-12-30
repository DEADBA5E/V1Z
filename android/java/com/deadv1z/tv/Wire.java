package com.deadv1z.tv;

import android.app.Activity;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;

// The decks' ethernet, when the phone is a client on it (a router on the wire
// handed it an address). Android finds no internet there and keeps the wifi or
// the cell as its default network, so what the link sends to the decks would
// leave by the wrong one. This asks for the ethernet as a network of its own
// and hands its handle to the native side, which ties the link's sockets to
// it. With ethernet tethering there is no such network and nothing is tied.
final class Wire {
    // The network's handle (Network.getNetworkHandle()); 0 when it is gone.
    private static native void wire(long handle);

    private final ConnectivityManager networks;
    private final ConnectivityManager.NetworkCallback watch = new ConnectivityManager.NetworkCallback() {
        private Network held;

        @Override
        public void onAvailable(Network network) {
            held = network;
            wire(network.getNetworkHandle());
        }

        @Override
        public void onLost(Network network) {
            // a second adapter's loss is not the loss of the one in use
            if (network.equals(held)) {
                held = null;
                wire(0);
            }
        }
    };
    private boolean asked;

    Wire(Activity activity) {
        networks = activity.getSystemService(ConnectivityManager.class);
        // The request keeps the internet capability the builder starts with:
        // a wire that hands out addresses declares it whether or not it leads
        // anywhere, and without it the request is answered by the phone's
        // own virtual ethernet (avf_tap, a local network no socket may be
        // tied to) ahead of the real one.
        NetworkRequest ethernet = new NetworkRequest.Builder()
                .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
                .build();
        try {
            networks.requestNetwork(ethernet, watch);
            asked = true;
        } catch (RuntimeException e) {
            // not allowed, or too many requests: the link goes by the default routes
            android.util.Log.w("deadsh0w", "can't ask for the ethernet network", e);
        }
    }

    void close() {
        if (asked) {
            asked = false;
            networks.unregisterNetworkCallback(watch);
            wire(0);
        }
    }
}
