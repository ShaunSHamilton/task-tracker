import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { github, orgs, ApiError } from "@/lib/api";

export function DashboardPage() {
  const { user, accessToken, logout } = useAuth();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data: ghStatus, isLoading: statusLoading } = useQuery({
    queryKey: ["github", "status"],
    queryFn: () => github.status(accessToken!),
    enabled: !!accessToken,
  });

  const { data: orgsData } = useQuery({
    queryKey: ["orgs"],
    queryFn: () => orgs.list(accessToken!),
    enabled: !!accessToken,
  });

  const connectMutation = useMutation({
    mutationFn: () => github.connectStart(accessToken!),
    onSuccess: (data) => {
      window.location.href = data.url;
    },
  });

  const syncMutation = useMutation({
    mutationFn: () => github.sync(accessToken!),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["github", "status"] });
    },
  });

  const handleLogout = async () => {
    await logout();
    navigate("/login");
  };

  return (
    <div className="min-h-screen p-8">
      <div className="mx-auto max-w-2xl space-y-6">
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-2xl font-semibold">Dashboard</h1>
            {user && (
              <p className="text-muted-foreground text-sm">{user.email}</p>
            )}
          </div>
          <div className="flex items-center gap-2">
            <Link to="/reports">
              <Button variant="outline" size="sm">Reports</Button>
            </Link>
            <Button variant="outline" size="sm" onClick={handleLogout}>
              Sign out
            </Button>
          </div>
        </div>

        <Card>
          <CardHeader>
            <CardTitle>GitHub</CardTitle>
            <CardDescription>
              Connect your GitHub account to sync your activity.
            </CardDescription>
          </CardHeader>
          <CardContent>
            {statusLoading ? (
              <p className="text-muted-foreground text-sm">Loading…</p>
            ) : ghStatus?.connected ? (
              <div className="space-y-4">
                <div className="space-y-1 text-sm">
                  <p>
                    Connected as{" "}
                    <span className="font-medium">
                      @{ghStatus.connection.github_username}
                    </span>
                  </p>
                  {ghStatus.connection.last_fetched_at ? (
                    <p className="text-muted-foreground">
                      Last synced:{" "}
                      {new Date(
                        ghStatus.connection.last_fetched_at
                      ).toLocaleString()}
                    </p>
                  ) : (
                    <p className="text-muted-foreground">Never synced</p>
                  )}
                </div>
                <Button
                  size="sm"
                  onClick={() => syncMutation.mutate()}
                  disabled={syncMutation.isPending}
                >
                  {syncMutation.isPending ? "Queuing…" : "Sync now"}
                </Button>
                {syncMutation.isSuccess && (
                  <p className="text-muted-foreground text-xs">
                    Sync queued — check back shortly.
                  </p>
                )}
                {syncMutation.isError && (
                  <p className="text-destructive text-xs">
                    {syncMutation.error instanceof ApiError
                      ? syncMutation.error.message
                      : "Failed to queue sync."}
                  </p>
                )}
              </div>
            ) : (
              <div className="space-y-3">
                <p className="text-muted-foreground text-sm">
                  No GitHub account connected.
                </p>
                <Button
                  size="sm"
                  onClick={() => connectMutation.mutate()}
                  disabled={connectMutation.isPending}
                >
                  {connectMutation.isPending ? "Redirecting…" : "Connect GitHub"}
                </Button>
                {connectMutation.isError && (
                  <p className="text-destructive text-xs">
                    {connectMutation.error instanceof ApiError
                      ? connectMutation.error.message
                      : "Failed to start connect flow."}
                  </p>
                )}
              </div>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <div>
                <CardTitle>Organisations</CardTitle>
                <CardDescription>
                  Share reports with your team.
                </CardDescription>
              </div>
              <Link to="/orgs/new">
                <Button variant="outline" size="sm">New org</Button>
              </Link>
            </div>
          </CardHeader>
          <CardContent>
            {!orgsData?.orgs.length ? (
              <p className="text-muted-foreground text-sm">
                No organisations yet.
              </p>
            ) : (
              <div className="space-y-2">
                {orgsData.orgs.map((org) => (
                  <Link
                    key={org.id}
                    to={`/orgs/${org.slug}`}
                    className="flex items-center justify-between rounded-md border border-border p-3 text-sm hover:bg-card/80 transition-colors"
                  >
                    <span className="font-medium">{org.name}</span>
                    <span className="text-muted-foreground font-mono text-xs">
                      {org.slug}
                    </span>
                  </Link>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
