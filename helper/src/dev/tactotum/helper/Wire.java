package dev.tactotum.helper;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;

/** Messages on a connection. See {@code docs/helper-protocol.md}. */
final class Wire {
    /** Nobody has more to say to us at once. */
    private static final int LARGEST = 4 * 1024 * 1024;

    static final byte[] NOTHING = {};

    /** One message: words, and bytes that are not words. */
    static final class Message {
        final String words;
        final byte[] bytes;

        Message(String words, byte[] bytes) {
            this.words = words;
            this.bytes = bytes;
        }
    }

    private final DataInputStream in;
    private final DataOutputStream out;

    Wire(InputStream in, OutputStream out) {
        this.in = new DataInputStream(in);
        this.out = new DataOutputStream(out);
    }

    /** Waits for the next message. */
    Message read() throws IOException {
        int words = in.readInt();
        int bytes = in.readInt();
        if (words < 0 || bytes < 0 || words > LARGEST || bytes > LARGEST) {
            throw new IOException("a message of impossible size");
        }
        byte[] text = new byte[words];
        in.readFully(text);
        byte[] rest = bytes == 0 ? NOTHING : new byte[bytes];
        in.readFully(rest);
        return new Message(new String(text, StandardCharsets.UTF_8), rest);
    }

    synchronized void write(String words, byte[] bytes) throws IOException {
        byte[] text = words.getBytes(StandardCharsets.UTF_8);
        // In one piece, so that it does not leave in several packets.
        byte[] whole = new byte[8 + text.length + bytes.length];
        put(whole, 0, text.length);
        put(whole, 4, bytes.length);
        System.arraycopy(text, 0, whole, 8, text.length);
        System.arraycopy(bytes, 0, whole, 8 + text.length, bytes.length);
        out.write(whole);
        out.flush();
    }

    private static void put(byte[] whole, int at, int number) {
        whole[at] = (byte) (number >>> 24);
        whole[at + 1] = (byte) (number >>> 16);
        whole[at + 2] = (byte) (number >>> 8);
        whole[at + 3] = (byte) number;
    }
}
