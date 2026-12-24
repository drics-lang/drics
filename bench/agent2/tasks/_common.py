"""Text shared by several tasks: anchors in the base codebases that edits attach to."""

# The line of app that writes an accepted order's ORDER line.
PY_ORDER_LINE = "        journal.write_lines(cfg.audit_path, [checkout.receipt_event(placed.receipt)])\n"
DR_ORDER_LINE = "                    journal.write_lines(cfg.audit_path, [checkout.receipt_event(placed.receipt)])?\n"

ORDERS_HEAD = "id,customer,items,codes,ship\n"
