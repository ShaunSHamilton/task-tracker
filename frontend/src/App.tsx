import { Navigate, Route, Routes } from "react-router-dom";
import { ProtectedRoute } from "@/components/protected-route";
import { LoginPage } from "@/pages/login";
import { RegisterPage } from "@/pages/register";
import { ForgotPasswordPage } from "@/pages/forgot-password";
import { AuthCallbackPage } from "@/pages/auth-callback";
import { DashboardPage } from "@/pages/dashboard";
import { ReportsPage } from "@/pages/reports";
import { ReportViewPage } from "@/pages/report-view";
import { OrgNewPage } from "@/pages/org-new";
import { OrgDetailPage } from "@/pages/org-detail";
import { OrgInviteAcceptPage } from "@/pages/org-invite-accept";
import { SharePage } from "@/pages/share";

export default function App() {
  return (
    <Routes>
      {/* Public */}
      <Route path="/login" element={<LoginPage />} />
      <Route path="/register" element={<RegisterPage />} />
      <Route path="/forgot-password" element={<ForgotPasswordPage />} />
      <Route path="/auth/callback" element={<AuthCallbackPage />} />
      <Route path="/share/:token" element={<SharePage />} />

      {/* Protected */}
      <Route element={<ProtectedRoute />}>
        <Route path="/dashboard" element={<DashboardPage />} />
        <Route path="/reports" element={<ReportsPage />} />
        <Route path="/reports/:id" element={<ReportViewPage />} />
        <Route path="/orgs/new" element={<OrgNewPage />} />
        {/* Invite accept must come before :slug to avoid "invites" matching as slug */}
        <Route path="/orgs/invites/:token" element={<OrgInviteAcceptPage />} />
        <Route path="/orgs/:slug" element={<OrgDetailPage />} />
      </Route>

      {/* Default */}
      <Route path="/" element={<Navigate to="/dashboard" replace />} />
      <Route path="*" element={<Navigate to="/dashboard" replace />} />
    </Routes>
  );
}
