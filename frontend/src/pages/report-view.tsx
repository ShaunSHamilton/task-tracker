import { useState } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useQuery, useMutation } from "@tanstack/react-query";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { reports } from "@/lib/api";

const POLL_INTERVAL_MS = 3000;

export function ReportViewPage() {
  const { id } = useParams<{ id: string }>();
  const { accessToken } = useAuth();
  const navigate = useNavigate();
  const [shareUrl, setShareUrl] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  const { data: report, isLoading } = useQuery({
    queryKey: ["reports", id],
    queryFn: () => reports.get(accessToken!, id!),
    enabled: !!accessToken && !!id,
    refetchInterval: (query) => {
      const status = query.state.data?.status;
      return status === "pending" || status === "generating"
        ? POLL_INTERVAL_MS
        : false;
    },
  });

  // PDF export polling
  const {
    data: exportData,
    refetch: refetchExport,
  } = useQuery({
    queryKey: ["reports", id, "export"],
    queryFn: () => reports.getExport(accessToken!, id!),
    enabled: false, // started manually
    refetchInterval: (query) => {
      const status = query.state.data?.status;
      return status === "pending" ? POLL_INTERVAL_MS : false;
    },
  });

  const shareMutation = useMutation({
    mutationFn: () => reports.share(accessToken!, id!),
    onSuccess: (data) => setShareUrl(data.url),
  });

  const exportMutation = useMutation({
    mutationFn: () => reports.exportPdf(accessToken!, id!),
    onSuccess: () => refetchExport(),
  });

  const deleteMutation = useMutation({
    mutationFn: () => reports.delete(accessToken!, id!),
    onSuccess: () => navigate("/reports"),
  });

  async function handleCopy() {
    if (!shareUrl) return;
    await navigator.clipboard.writeText(shareUrl);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }

  const mailtoHref = shareUrl
    ? `mailto:?subject=${encodeURIComponent(report?.title ?? "Activity report")}&body=${encodeURIComponent(`Here is my activity report:\n${shareUrl}`)}`
    : undefined;

  return (
    <div className="p-8">
      <div className="mx-auto max-w-4xl space-y-6">
        <div>
          {report && (
            <div className="mt-2 flex items-start justify-between gap-4">
              <div>
                <div className="flex items-center gap-3">
                  <h1 className="text-2xl font-semibold">{report.title}</h1>
                  {confirmDelete ? (
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted-foreground">Delete?</span>
                      <Button
                        variant="destructive"
                        size="sm"
                        onClick={() => deleteMutation.mutate()}
                        disabled={deleteMutation.isPending}
                      >
                        {deleteMutation.isPending ? "Deleting…" : "Yes, delete"}
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setConfirmDelete(false)}
                      >
                        Cancel
                      </Button>
                    </div>
                  ) : (
                    <Button
                      variant="ghost"
                      size="sm"
                      className="text-muted-foreground hover:text-destructive"
                      onClick={() => setConfirmDelete(true)}
                    >
                      Delete
                    </Button>
                  )}
                </div>
                <p className="text-muted-foreground text-sm">
                  {report.period_start} – {report.period_end}
                </p>
              </div>

              {report.status === "completed" && (
                <div className="flex flex-col items-end gap-2 shrink-0">
                  {/* Share */}
                  <div className="flex items-center gap-2">
                    {shareUrl ? (
                      <>
                        <code className="text-muted-foreground text-xs font-mono truncate max-w-40">
                          {shareUrl}
                        </code>
                        <Button variant="outline" size="sm" onClick={handleCopy}>
                          {copied ? "Copied!" : "Copy"}
                        </Button>
                        {mailtoHref && (
                          <a href={mailtoHref}>
                            <Button variant="outline" size="sm">Email</Button>
                          </a>
                        )}
                      </>
                    ) : (
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => shareMutation.mutate()}
                        disabled={shareMutation.isPending}
                      >
                        {shareMutation.isPending ? "Sharing…" : "Share"}
                      </Button>
                    )}
                  </div>

                  {/* PDF export */}
                  {exportData?.status === "completed" && exportData.download_url ? (
                    <a href={exportData.download_url} target="_blank" rel="noreferrer">
                      <Button variant="outline" size="sm">Download PDF</Button>
                    </a>
                  ) : exportData?.status === "pending" ? (
                    <Button variant="outline" size="sm" disabled>
                      Generating PDF…
                    </Button>
                  ) : exportData?.status === "failed" ? (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => exportMutation.mutate()}
                    >
                      Retry PDF export
                    </Button>
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => exportMutation.mutate()}
                      disabled={exportMutation.isPending}
                    >
                      {exportMutation.isPending ? "Starting…" : "Export PDF"}
                    </Button>
                  )}
                </div>
              )}
            </div>
          )}
        </div>

        {isLoading ? (
          <p className="text-muted-foreground text-sm">Loading…</p>
        ) : !report ? (
          <p className="text-muted-foreground text-sm">Report not found.</p>
        ) : report.status === "pending" || report.status === "generating" ? (
          <Card>
            <CardContent className="pt-6">
              <p className="text-muted-foreground text-sm animate-pulse">
                {report.status === "pending"
                  ? "Queued for generation…"
                  : "Generating report…"}
              </p>
            </CardContent>
          </Card>
        ) : report.status === "failed" ? (
          <Card>
            <CardContent className="pt-6 space-y-2">
              <p className="text-destructive text-sm font-medium">
                Generation failed
              </p>
              {report.error_message && (
                <p className="text-muted-foreground text-xs font-mono">
                  {report.error_message}
                </p>
              )}
            </CardContent>
          </Card>
        ) : (
          <Card>
            <CardContent className="pt-6">
              <div className="prose prose-invert prose-sm max-w-none">
                <ReactMarkdown remarkPlugins={[remarkGfm]}>
                  {report.content_md ?? ""}
                </ReactMarkdown>
              </div>
            </CardContent>
          </Card>
        )}
      </div>
    </div>
  );
}
