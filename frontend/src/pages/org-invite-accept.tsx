import { useEffect, useState } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useAuth } from "@/contexts/auth-context";
import { orgs, ApiError } from "@/lib/api";

export function OrgInviteAcceptPage() {
  const { token } = useParams<{ token: string }>();
  const { accessToken } = useAuth();
  const navigate = useNavigate();
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!accessToken || !token) return;

    orgs
      .acceptInvite(accessToken, token)
      .then((org) => navigate(`/orgs/${org.slug}`))
      .catch((e) => {
        setError(e instanceof ApiError ? e.message : "Failed to accept invite.");
      });
  }, [accessToken, token, navigate]);

  if (error) {
    return (
      <div className="min-h-screen p-8">
        <div className="mx-auto max-w-md space-y-2">
          <h1 className="text-2xl font-semibold">Invite error</h1>
          <p className="text-destructive text-sm">{error}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen p-8">
      <div className="mx-auto max-w-md">
        <p className="text-muted-foreground text-sm">Accepting invite…</p>
      </div>
    </div>
  );
}
