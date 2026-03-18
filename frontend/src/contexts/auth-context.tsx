import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { auth, type User } from "@/lib/api";

interface AuthState {
  user: User | null;
  accessToken: string | null;
  isLoading: boolean;
}

interface AuthContextValue extends AuthState {
  login: (token: string, user: User) => void;
  logout: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | null>(null);

const SESSION_KEY = "auth_session";

interface StoredSession {
  user: User;
  accessToken: string;
}

function readSession(): StoredSession | null {
  try {
    const raw = sessionStorage.getItem(SESSION_KEY);
    return raw ? (JSON.parse(raw) as StoredSession) : null;
  } catch {
    return null;
  }
}

function writeSession(data: StoredSession | null) {
  try {
    if (data) {
      sessionStorage.setItem(SESSION_KEY, JSON.stringify(data));
    } else {
      sessionStorage.removeItem(SESSION_KEY);
    }
  } catch {
    // sessionStorage unavailable (e.g. private browsing with strict settings)
  }
}

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const stored = readSession();
  const [state, setState] = useState<AuthState>({
    user: stored?.user ?? null,
    accessToken: stored?.accessToken ?? null,
    // Skip loading spinner if we already have a cached session; still refresh in background
    isLoading: !stored,
  });

  // Attempt silent refresh on mount (uses the HttpOnly refresh cookie)
  const initialized = useRef(false);
  useEffect(() => {
    if (initialized.current) return;
    initialized.current = true;

    auth
      .refresh()
      .then(({ access_token, user }) => {
        writeSession({ user, accessToken: access_token });
        setState({ user, accessToken: access_token, isLoading: false });
      })
      .catch(() => {
        writeSession(null);
        setState({ user: null, accessToken: null, isLoading: false });
      });
  }, []);

  const login = useCallback((accessToken: string, user: User) => {
    writeSession({ user, accessToken });
    setState({ user, accessToken, isLoading: false });
  }, []);

  const logout = useCallback(async () => {
    await auth.logout().catch(() => {});
    writeSession(null);
    setState({ user: null, accessToken: null, isLoading: false });
  }, []);

  return (
    <AuthContext.Provider value={{ ...state, login, logout }}>
      {children}
    </AuthContext.Provider>
  );
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error("useAuth must be used within <AuthProvider>");
  return ctx;
}
