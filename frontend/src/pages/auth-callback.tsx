import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { auth } from "@/lib/api";
import { useAuth } from "@/contexts/auth-context";

/**
 * Landing page after OAuth redirects.
 * The backend sets the refresh cookie before redirecting here.
 * We call /auth/refresh to exchange it for an access token.
 */
export function AuthCallbackPage() {
  const { login } = useAuth();
  const navigate = useNavigate();

  useEffect(() => {
    auth
      .refresh()
      .then(({ access_token, user }) => {
        login(access_token, user);
        navigate("/dashboard", { replace: true });
      })
      .catch(() => {
        navigate("/login?error=oauth_failed", { replace: true });
      });
  }, [login, navigate]);

  return (
    <div className="flex h-screen items-center justify-center">
      <span className="text-muted-foreground text-sm">Completing sign in…</span>
    </div>
  );
}
