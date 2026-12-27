package dev.tactotum.helper;

import android.net.LocalSocket;
import android.os.SystemClock;
import java.io.IOException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import org.json.JSONException;
import org.json.JSONObject;

/** One connection. Questions are answered as soon as their answer is known, in any order. */
final class Client {
    private final LocalSocket socket;
    private final Body body;
    private final Consumer<Client> left;
    private final Wire wire;
    private final ExecutorService workers = Executors.newCachedThreadPool();
    private volatile long heard = SystemClock.uptimeMillis();
    private volatile boolean saidGoodbye;

    Client(LocalSocket socket, Body body, Consumer<Client> left) throws IOException {
        this.socket = socket;
        this.body = body;
        this.left = left;
        this.wire = new Wire(socket.getInputStream(), socket.getOutputStream());
    }

    void start() {
        new Thread(this::listen, "client").start();
    }

    private void listen() {
        try {
            while (true) {
                Wire.Message message = wire.read();
                heard = SystemClock.uptimeMillis();
                JSONObject request = new JSONObject(message.words);
                String what = request.optString("do");
                saidGoodbye = what.equals("bye");
                if (saidGoodbye || what.equals("here")) {
                    continue; // Neither wants an answer.
                }
                workers.execute(() -> answer(request, message.bytes));
            }
        } catch (IOException | JSONException e) {
            // The laptop has hung up, or somebody speaks to us who should not.
        }
        body.release(this);
        workers.shutdown();
        try {
            socket.close();
        } catch (IOException e) {
            // It is closed already.
        }
        left.accept(this);
    }

    /** The laptop went without a word: it was killed, it sleeps, the cable was pulled, or it is out of reach. */
    boolean hasVanished() {
        return !saidGoodbye;
    }

    /** When we last heard of the laptop. */
    long heard() {
        return heard;
    }

    /** Ends the connection from our side. */
    void hangUp() {
        Log.attempt("hang up", socket::shutdownInput); // Whoever reads there wakes up and tidies up.
    }

    private void answer(JSONObject request, byte[] bytes) {
        long id = request.optLong("id");
        String answer;
        byte[] rest = Wire.NOTHING;
        try {
            Wire.Message done = body.serve(this, request, bytes);
            answer = "{\"id\":" + id + ",\"ok\":" + done.words + "}";
            rest = done.bytes;
        } catch (Refused refused) {
            answer = failure(id, refused.kind, refused.getMessage());
        } catch (Exception e) {
            Log.warn("could not " + request.optString("do"), e);
            answer = failure(id, Refused.OTHER, "the helper on the phone stumbled: " + e);
        }
        send(answer, rest);
    }

    private static String failure(long id, String kind, String why) {
        return "{\"id\":" + id + ",\"failed\":" + JSONObject.quote(kind) + ",\"why\":" + JSONObject.quote(why) + "}";
    }

    void tell(String news) {
        send("{\"news\":" + news + "}", Wire.NOTHING);
    }

    private void send(String words, byte[] bytes) {
        try {
            wire.write(words, bytes);
        } catch (IOException e) {
            // Whoever reads on this connection notices it as well, and tidies up.
        }
    }
}
