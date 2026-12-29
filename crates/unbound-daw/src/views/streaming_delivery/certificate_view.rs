use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::theme::Token;

use crate::views::streaming_delivery::copy::{
    COPY_ACC_CERTIFICATE_PANEL, COPY_BADGE_COMPLIANT, COPY_BADGE_EXCEEDED, COPY_CERT_EMPTY,
    COPY_SECTION_CERTIFICATE, format_badge_detail, format_certificate_metrics,
    format_file_checksum_line,
};
use crate::views::streaming_delivery::types::{
    ComplianceCertificatePreview, KEY_DELIVERY_CERTIFICATE_PANEL,
    StreamingDeliveryViewportMetrics, delivery_key, indexed_delivery_key,
};

pub fn build_compliance_certificate_preview(
    preview: Option<&ComplianceCertificatePreview>,
    metrics: StreamingDeliveryViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 6.0 } else { 10.0 },
            6.0,
            if metrics.narrow { 6.0 } else { 10.0 },
            6.0,
        ))
        .gap(5.0);

    view.container(KEY_DELIVERY_CERTIFICATE_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            delivery_key("daw_delivery_cert_header"),
            header_desc,
            |row| {
                row.text(
                    delivery_key("daw_delivery_cert_title"),
                    COPY_SECTION_CERTIFICATE,
                    TextStyle::sized(12.0),
                );
                if let Some(cert) = preview {
                    row.badge(
                        delivery_key("daw_delivery_cert_verdict"),
                        BadgeDesc::label(if cert.all_passed {
                            COPY_BADGE_COMPLIANT
                        } else {
                            COPY_BADGE_EXCEEDED
                        }),
                    );
                }
            },
        );

        let Some(cert) = preview else {
            panel.text(
                delivery_key("daw_delivery_cert_empty_text"),
                COPY_CERT_EMPTY,
                TextStyle::sized(11.0),
            );
            return;
        };

        panel.text(
            delivery_key("daw_delivery_cert_metrics_text"),
            format_certificate_metrics(
                cert.integrated_lufs,
                cert.short_term_max_lufs,
                cert.loudness_range_lu,
                cert.true_peak_dbtp,
            ),
            TextStyle::sized(11.0),
        );

        let badges_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            delivery_key("daw_delivery_cert_badges_row"),
            badges_row_desc,
            |row| {
                for (idx, badge) in cert.badges.iter().enumerate() {
                    row.badge(
                        indexed_delivery_key(delivery_key("daw_delivery_cert_badge"), idx),
                        BadgeDesc::label(format_badge_detail(
                            &badge.platform_label,
                            badge.loudness_delta_lu,
                            badge.true_peak_margin_db,
                            badge.compliant,
                        )),
                    );
                }
            },
        );

        for (idx, file) in cert.files.iter().take(6).enumerate() {
            panel.text(
                indexed_delivery_key(delivery_key("daw_delivery_cert_file_line"), idx),
                format_file_checksum_line(
                    &file.file_name,
                    &file.kind_label,
                    file.post_lufs,
                    file.post_true_peak_dbtp,
                    &file.sha256_prefix,
                ),
                TextStyle::sized(11.0),
            );
        }
    });
    view.declare_semantic(
        KEY_DELIVERY_CERTIFICATE_PANEL,
        Role::Group,
        COPY_ACC_CERTIFICATE_PANEL,
    );
}
