import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAuth } from "@/contexts/auth-context";
import { orgs, ApiError, type OrgReportSummary } from "@/lib/api";

function StatusBadge({ status }: { status: OrgReportSummary["status"] }) {
  const styles = {
    pending: "text-muted-foreground",
    generating: "text-yellow-400",
    completed: "text-green-400",
    failed: "text-destructive",
  } as const;
  return <span className={styles[status]}>{status}</span>;
}

export function OrgDetailPage() {
  const { slug } = useParams<{ slug: string }>();
  const { accessToken } = useAuth();
  const queryClient = useQueryClient();

  const { data, isLoading } = useQuery({
    queryKey: ["orgs", slug],
    queryFn: () => orgs.get(accessToken!, slug!),
    enabled: !!accessToken && !!slug,
  });

  const { data: reportsData } = useQuery({
    queryKey: ["orgs", slug, "reports"],
    queryFn: () => orgs.listReports(accessToken!, slug!),
    enabled: !!accessToken && !!slug,
  });

  const [inviteEmail, setInviteEmail] = useState("");
  const [inviteError, setInviteError] = useState<string | null>(null);
  const [inviteSuccess, setInviteSuccess] = useState(false);

  const inviteMutation = useMutation({
    mutationFn: () => orgs.invite(accessToken!, slug!, inviteEmail.trim()),
    onSuccess: () => {
      setInviteEmail("");
      setInviteError(null);
      setInviteSuccess(true);
      queryClient.invalidateQueries({ queryKey: ["orgs", slug] });
    },
    onError: (e) => {
      setInviteError(
        e instanceof ApiError ? e.message : "Failed to send invite."
      );
    },
  });

  if (isLoading) {
    return (
      <div className="min-h-screen p-8">
        <p className="text-muted-foreground text-sm">Loading…</p>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="min-h-screen p-8">
        <p className="text-muted-foreground text-sm">Organisation not found.</p>
      </div>
    );
  }

  const { org, members, caller_role } = data;
  const isAdmin = caller_role === "admin";

  return (
    <div className="min-h-screen p-8">
      <div className="mx-auto max-w-2xl space-y-6">
        <div>
          <Link
            to="/dashboard"
            className="text-muted-foreground text-sm hover:underline"
          >
            ← Dashboard
          </Link>
          <h1 className="mt-2 text-2xl font-semibold">{org.name}</h1>
          <p className="text-muted-foreground text-sm font-mono">
            {org.slug}
          </p>
        </div>

        {/* Members */}
        <Card>
          <CardHeader>
            <CardTitle>Members</CardTitle>
            <CardDescription>{members.length} member{members.length !== 1 ? "s" : ""}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {members.map((m) => (
              <div key={m.user_id} className="flex items-center justify-between text-sm">
                <div>
                  <span className="font-medium">{m.display_name}</span>
                  <span className="text-muted-foreground ml-2">{m.email}</span>
                </div>
                <span className="text-muted-foreground capitalize">{m.role}</span>
              </div>
            ))}
          </CardContent>
        </Card>

        {/* Invite (admin only) */}
        {isAdmin && (
          <Card>
            <CardHeader>
              <CardTitle>Invite member</CardTitle>
              <CardDescription>
                Send an invitation email to a new member.
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="flex gap-2">
                <div className="flex-1 space-y-1">
                  <Label htmlFor="invite-email">Email address</Label>
                  <Input
                    id="invite-email"
                    type="email"
                    value={inviteEmail}
                    onChange={(e) => {
                      setInviteEmail(e.target.value);
                      setInviteSuccess(false);
                    }}
                    placeholder="colleague@example.com"
                  />
                </div>
                <div className="flex items-end">
                  <Button
                    size="sm"
                    onClick={() => {
                      setInviteError(null);
                      setInviteSuccess(false);
                      inviteMutation.mutate();
                    }}
                    disabled={!inviteEmail.trim() || inviteMutation.isPending}
                  >
                    {inviteMutation.isPending ? "Sending…" : "Send invite"}
                  </Button>
                </div>
              </div>
              {inviteSuccess && (
                <p className="text-green-400 text-xs">Invite sent.</p>
              )}
              {inviteError && (
                <p className="text-destructive text-xs">{inviteError}</p>
              )}
            </CardContent>
          </Card>
        )}

        {/* Shared reports */}
        <Card>
          <CardHeader>
            <CardTitle>Shared reports</CardTitle>
            <CardDescription>
              Reports from members that are visible to this organisation.
            </CardDescription>
          </CardHeader>
          <CardContent>
            {!reportsData?.reports.length ? (
              <p className="text-muted-foreground text-sm">
                No reports shared with this organisation yet.
              </p>
            ) : (
              <div className="space-y-3">
                {reportsData.reports.map((r) => (
                  <Link key={r.id} to={`/reports/${r.id}`}>
                    <div className="flex items-center justify-between rounded-md border border-border p-3 text-sm hover:bg-card/80 transition-colors">
                      <div>
                        <p className="font-medium">{r.title}</p>
                        <p className="text-muted-foreground text-xs">
                          {r.period_start} – {r.period_end} · {r.author_name}
                        </p>
                      </div>
                      <StatusBadge status={r.status} />
                    </div>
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
