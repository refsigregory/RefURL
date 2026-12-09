import { Router } from 'express';
import { body } from 'express-validator';
import { validate } from '../../middleware/validation';
import { asyncHandler } from '../../middleware/errorHandler';
import { authenticate, optionalAuthenticate } from '../../middleware/auth';
import * as urlController from '../../controllers/url.controller';
import { isSafeRedirectUrl } from '../../utils/url';

const router = Router();

const SHORT_CODE = /^[A-Za-z0-9_-]{4,10}$/;

const originalUrl = () =>
  body('original_url')
    .isString()
    .bail()
    .trim()
    .custom(isSafeRedirectUrl)
    .withMessage('original_url must be an absolute http or https URL');

const title = () =>
  body('title')
    .optional({ values: 'null' })
    .isString()
    .withMessage('title must be a string')
    .bail()
    .trim()
    .isLength({ max: 255 })
    .withMessage('title must be at most 255 characters');

const shortCode = () =>
  body('short_code')
    .optional({ values: 'falsy' })
    .isString()
    .bail()
    .trim()
    .matches(SHORT_CODE)
    .withMessage("short_code must be 4-10 letters, digits, '-' or '_'");

// Public routes
router.get('/go/:shortCode', asyncHandler(urlController.redirectToOriginal));

router.post(
  '/shorten',
  optionalAuthenticate,
  validate([originalUrl(), title(), shortCode()]),
  asyncHandler(urlController.shortenUrl)
);

// Owner-scoped routes
router.use(authenticate);

router.post(
  '/',
  validate([originalUrl(), title(), shortCode()]),
  asyncHandler(urlController.addUrl)
);

router.get('/', asyncHandler(urlController.getUserUrls));

router.get('/:id', asyncHandler(urlController.getUrlById));

router.put(
  '/:id',
  validate([originalUrl().optional(), title(), shortCode()]),
  asyncHandler(urlController.updateUrl)
);

router.delete('/:id', asyncHandler(urlController.deleteUrl));

export default router;
