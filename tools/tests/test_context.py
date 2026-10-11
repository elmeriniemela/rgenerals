"""Bounded context, stale-anchor detection and canonical brief contracts."""
import unittest
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from unittest.mock import patch

import check_docs
import context


class ContextTests(unittest.TestCase):
    def test_default_brief_budget_and_ownership(self):
        self.assertEqual(check_docs.check(), [])
        result = context.packet()
        self.assertIn('STATUS.md SHA256', result)
        self.assertIn('docs/NEXT.md SHA256', result)
        self.assertLessEqual(len(result.splitlines()), 260)
        self.assertLessEqual(len(result), 24000)
        self.assertNotIn('ADVERSARIAL_REVIEW', result)

    def test_sections_end_at_sibling_and_missing_anchors_fail(self):
        lines = ['# Title', '## Wanted', 'x', '### Child', 'y', '## Other', 'z']
        self.assertEqual(list(context.section(lines, 'Wanted')), [1, 2, 3, 4])
        with self.assertRaises(ValueError):
            context.section(lines, 'Moved')
        with self.assertRaises(ValueError):
            context.read('../outside')

    def test_source_is_explicit_bounded_and_hashed(self):
        with patch.object(context, 'read', return_value=(['needle']*1000, 'digest')) as read:
            result = context.packet(symbols=[('source.cpp', 'needle')], max_lines=20)
            self.assertIn('Budget reached', result)
            self.assertLessEqual(len(result.splitlines()), 20)
            read.assert_called_once_with('source.cpp')
        result = context.packet(sections=[('docs/WORKFLOW.md', 'Documentation ownership')])
        self.assertIn('docs/WORKFLOW.md SHA256', result)
        self.assertNotIn('docs/STATUS.md SHA256', result)
        self.assertNotIn('docs/NEXT.md SHA256', result)
        with self.assertRaises(ValueError):
            context.packet(symbols=[('docs/STATUS.md', 'missing symbol marker')])
