package dev.tactotum.helper;

import android.os.IBinder;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/**
 * Reaches parts of Android that are not promised to stay as they are.
 *
 * <p>Everything here fails with a {@link Missing} that names what was not there, so that a new version of Android
 * gives a clear message instead of a riddle.
 */
final class Hidden {
    private Hidden() {}

    /** This version of Android does not have what we were looking for. */
    static final class Missing extends RuntimeException {
        Missing(String what, Throwable cause) {
            super("this version of Android has no " + what, cause);
        }
    }

    static Class<?> type(String name) {
        try {
            return Class.forName(name);
        } catch (ClassNotFoundException e) {
            throw new Missing(name, e);
        }
    }

    static Method method(Class<?> type, String name, Class<?>... parameters) {
        for (Class<?> at = type; at != null; at = at.getSuperclass()) {
            try {
                Method method = at.getDeclaredMethod(name, parameters);
                method.setAccessible(true);
                return method;
            } catch (NoSuchMethodException e) {
                // It may be further up.
            }
        }
        throw new Missing(type.getSimpleName() + "." + name, null);
    }

    static boolean has(Class<?> type, String name, Class<?>... parameters) {
        try {
            method(type, name, parameters);
            return true;
        } catch (Missing e) {
            return false;
        }
    }

    static Constructor<?> constructor(Class<?> type, Class<?>... parameters) {
        try {
            Constructor<?> constructor = type.getDeclaredConstructor(parameters);
            constructor.setAccessible(true);
            return constructor;
        } catch (NoSuchMethodException e) {
            throw new Missing("way to make a " + type.getSimpleName(), e);
        }
    }

    static Object make(Constructor<?> constructor, Object... arguments) {
        try {
            return constructor.newInstance(arguments);
        } catch (InvocationTargetException e) {
            throw unwrapped(e);
        } catch (ReflectiveOperationException e) {
            throw new Missing(constructor.getDeclaringClass().getSimpleName(), e);
        }
    }

    static Object call(Method method, Object target, Object... arguments) {
        try {
            return method.invoke(target, arguments);
        } catch (InvocationTargetException e) {
            throw unwrapped(e);
        } catch (IllegalAccessException e) {
            throw new Missing(method.getName(), e);
        }
    }

    /** Calls a method without parameters. */
    static Object get(Object target, String name) {
        return call(method(target.getClass(), name), target);
    }

    static Field field(Class<?> type, String name) {
        for (Class<?> at = type; at != null; at = at.getSuperclass()) {
            try {
                Field field = at.getDeclaredField(name);
                field.setAccessible(true);
                return field;
            } catch (NoSuchFieldException e) {
                // It may be further up.
            }
        }
        throw new Missing(type.getSimpleName() + "." + name, null);
    }

    static Object read(Object target, String name) {
        try {
            return field(target.getClass(), name).get(target);
        } catch (IllegalAccessException e) {
            throw new Missing(name, e);
        }
    }

    static void write(Object target, Class<?> type, String name, Object value) {
        try {
            field(type, name).set(target, value);
        } catch (IllegalAccessException e) {
            throw new Missing(name, e);
        }
    }

    /** A service of the system, such as {@code activity}, as the interface that belongs to it. */
    static Object service(String name, String interfaceName) {
        IBinder binder =
                (IBinder) call(method(type("android.os.ServiceManager"), "getService", String.class), null, name);
        if (binder == null) {
            throw new Missing("service " + name, null);
        }
        return call(method(type(interfaceName + "$Stub"), "asInterface", IBinder.class), null, binder);
    }

    private static RuntimeException unwrapped(InvocationTargetException e) {
        Throwable cause = e.getCause();
        if (cause instanceof Error) {
            throw (Error) cause;
        }
        return cause instanceof RuntimeException ? (RuntimeException) cause : new RuntimeException(cause);
    }
}
