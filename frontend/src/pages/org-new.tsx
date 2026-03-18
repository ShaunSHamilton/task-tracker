import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useMutation } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAuth } from "@/contexts/auth-context";
import { orgs, ApiError } from "@/lib/api";

export function OrgNewPage() {
  const { accessToken } = useAuth();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const mutation = useMutation({
    mutationFn: () => orgs.create(accessToken!, { name: name.trim() }),
    onSuccess: (org) => {
      navigate(`/orgs/${org.slug}`);
    },
    onError: (e) => {
      setError(
        e instanceof ApiError ? e.message : "Failed to create organisation."
      );
    },
  });

  return (
    <div className="min-h-screen p-8">
      <div className="mx-auto max-w-md space-y-6">
        <div>
          <Link
            to="/dashboard"
            className="text-muted-foreground text-sm hover:underline"
          >
            ← Dashboard
          </Link>
          <h1 className="mt-2 text-2xl font-semibold">Create organisation</h1>
        </div>

        <Card>
          <CardHeader>
            <CardTitle>Organisation details</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="space-y-1">
              <Label htmlFor="name">Name</Label>
              <Input
                id="name"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Acme Corp"
                onKeyDown={(e) => {
                  if (e.key === "Enter" && name.trim()) {
                    setError(null);
                    mutation.mutate();
                  }
                }}
              />
            </div>
            {error && <p className="text-destructive text-sm">{error}</p>}
            <Button
              className="w-full"
              onClick={() => {
                setError(null);
                mutation.mutate();
              }}
              disabled={!name.trim() || mutation.isPending}
            >
              {mutation.isPending ? "Creating…" : "Create"}
            </Button>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
