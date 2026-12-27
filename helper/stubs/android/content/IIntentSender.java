package android.content;

import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.IInterface;
import android.os.RemoteException;

/** Only for the compiler: the phone has the real one. */
public interface IIntentSender extends IInterface {
    void send(
            int code,
            Intent intent,
            String resolvedType,
            IBinder token,
            IIntentReceiver finished,
            String permission,
            Bundle options)
            throws RemoteException;

    /** What an implementation is made from. */
    abstract class Stub extends Binder implements IIntentSender {
        @Override
        public IBinder asBinder() {
            throw new UnsupportedOperationException("only for the compiler");
        }
    }
}
