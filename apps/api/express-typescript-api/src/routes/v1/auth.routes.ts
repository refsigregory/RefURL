import { Router } from 'express';
import { body } from 'express-validator';
import { validate } from '../../middleware/validation';
import { asyncHandler } from '../../middleware/errorHandler';
import * as authController from '../../controllers/auth.controller';
import { authLimiter } from '../../middleware/security';

const router = Router();

router.use(authLimiter);

router.post(
  '/register',
  validate([
    body('email')
      .isString()
      .bail()
      .trim()
      .isEmail()
      .withMessage('Valid email is required')
      .bail()
      .isLength({ max: 255 })
      .toLowerCase(),
    body('password')
      .isString()
      .bail()
      .isLength({ min: 8, max: 128 })
      .withMessage('Password must be between 8 and 128 characters'),
    body('name')
      .isString()
      .bail()
      .trim()
      .notEmpty()
      .withMessage('Name is required')
      .bail()
      .isLength({ max: 255 })
      .withMessage('Name must be at most 255 characters'),
  ]),
  asyncHandler(authController.register)
);

router.post(
  '/login',
  validate([
    body('email')
      .isString()
      .bail()
      .trim()
      .toLowerCase()
      .notEmpty()
      .withMessage('Email is required'),
    body('password')
      .isString()
      .bail()
      .notEmpty()
      .withMessage('Password is required'),
  ]),
  asyncHandler(authController.login)
);

export default router;
